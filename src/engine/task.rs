//! A download: persistent info, live segment map, speed meter and pause control.

use super::check::{Checksum, Validators};
use super::http::Headers;
use super::limiter::RateLimiter;
use super::segments::SegmentMap;
use super::video::{self, VideoJob};
use super::torrent::{TorrentMeta, TorrentView};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Queued,
    Connecting,
    Downloading,
    Paused,
    Completed,
    Error,
}

impl Status {
    pub fn is_active(self) -> bool {
        matches!(self, Status::Connecting | Status::Downloading)
    }
    pub fn label(self) -> &'static str {
        match self {
            Status::Queued => "Queued",
            Status::Connecting => "Connecting…",
            Status::Downloading => "Downloading",
            Status::Paused => "Paused",
            Status::Completed => "Complete",
            Status::Error => "Error",
        }
    }
}

/// Everything about a download that is saved to disk.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskInfo {
    pub url: String,
    pub download_url: String,
    pub directory: PathBuf,
    pub filename: Option<String>,
    pub referrer: Option<String>,
    pub cookies: Option<String>,
    pub user_agent: Option<String>,
    pub connections: usize,
    pub size: Option<u64>,
    pub resumable: bool,
    pub etag: Option<String>,
    pub status: Status,
    pub error: Option<String>,
    pub added: u64,
    pub completed: Option<u64>,
    pub category_base: Option<PathBuf>, // choose the category folder once the name is known
    #[serde(default)]
    pub speed_limit_kib: u64, // this download only, 0 = unlimited
    #[serde(default)]
    pub content_type: Option<String>, // as the server said ("text/html": a web page, maybe with a video)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<VideoJob>, // a video from a web page, downloaded by yt-dlp
    /// A torrent's own details; None for other downloads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torrent: Option<TorrentMeta>,
    /// What tells, on resuming, whether the server's file is still this one.
    #[serde(default)]
    pub validators: Validators,
    /// The checksum the user gave: the finished file must have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum: Option<Checksum>,
    /// The one the server gave (Repr-Digest / Digest), checked when the user gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_checksum: Option<Checksum>,
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl TaskInfo {
    pub fn new(url: String, directory: PathBuf, connections: usize) -> Self {
        TaskInfo {
            download_url: url.clone(),
            url,
            directory,
            filename: None,
            referrer: None,
            cookies: None,
            user_agent: None,
            connections,
            size: None,
            resumable: false,
            etag: None,
            status: Status::Queued,
            error: None,
            added: unix_now(),
            completed: None,
            category_base: None,
            speed_limit_kib: 0,
            content_type: None,
            video: None,
            torrent: None,
            validators: Validators::default(),
            checksum: None,
            server_checksum: None,
        }
    }

    pub fn headers(&self) -> Headers {
        Headers {
            user_agent: self.user_agent.clone(),
            referrer: self.referrer.clone(),
            cookies: self.cookies.clone(),
            extra: vec![],
        }
    }

    pub fn path(&self) -> PathBuf {
        self.directory.join(self.filename.as_deref().unwrap_or("download"))
    }
}

pub struct Task {
    pub id: String,
    pub info: Mutex<TaskInfo>,
    pub segments: Mutex<Option<Arc<SegmentMap>>>,
    pub cancel: Mutex<CancellationToken>,
    pub runner: Mutex<Option<tokio::task::JoinHandle<()>>>,
    pub limiter: Arc<RateLimiter>,
    /// Started while its "Download file info" dialog is still open (like IDM): not listed,
    /// not saved, no events, until the dialog confirms it.
    pub pending: AtomicBool,
    /// Not listed nor saved, yet says when it's done (TurboDM's own update).
    pub unlisted: AtomicBool,
    /// Wakes the running download to add connections up to `info.connections` (a torrent
    /// waiting for its add dialog: that it was confirmed).
    pub grow: tokio::sync::Notify,
    /// A video download's activity (and its parts, while yt-dlp downloads it).
    pub video: video::Live,
    /// A torrent's live numbers, from its runner.
    pub torrent: Mutex<TorrentView>,
    /// Finished, but its file isn't where it was saved any more: moved or deleted outside
    /// TurboDM (`Manager::check_files` looks now and then).
    pub missing: AtomicBool,
    /// Its parts all in, being put together into its finished file (not saved): how far, 0 to 1.
    joining: Mutex<Option<f64>>,
    meter: Mutex<Meter>,
}

/// Keep speed, the ETA average and the time of the last byte in a single sample window.
#[derive(Default)]
struct Meter {
    samples: VecDeque<(Instant, u64)>,
    last_change: Option<Instant>,
    speed: f64,
    steady: f64,
    waiting: bool,
}

impl Meter {
    fn sample(&mut self, now: Instant, total: u64) {
        let previous = self.samples.back().map(|&(_, bytes)| bytes);
        if previous.is_some_and(|bytes| total < bytes) {
            *self = Self::default(); // stream restarted
        }
        if previous != Some(total) {
            self.last_change = Some(now);
        }
        let idle = now.saturating_duration_since(self.last_change.unwrap_or(now));
        self.waiting = idle.as_secs() >= 4;
        self.samples.push_back((now, total));
        while self.samples.len() > 2 && now.duration_since(self.samples[0].0).as_secs_f64() > 2.0 {
            self.samples.pop_front();
        }
        let (start, bytes) = self.samples[0];
        let elapsed = now.duration_since(start).as_secs_f64();
        self.speed = if elapsed > 0.0 && idle.as_secs() < 2 { (total - bytes) as f64 / elapsed } else { 0.0 };
        // Never decay towards an infinitesimal speed on a dead connection. The first
        // bytes back start a fresh estimate, independent of how long the outage lasted.
        if self.speed == 0.0 {
            self.steady = 0.0;
            if idle.as_secs() >= 2 {
                self.samples.drain(..self.samples.len() - 1);
            }
        } else if self.steady == 0.0 {
            self.steady = self.speed;
        } else {
            self.steady += (self.speed - self.steady) * 0.02;
        }
    }
}

impl Task {
    pub fn new(id: String, info: TaskInfo, segments: Option<SegmentMap>) -> Arc<Self> {
        Arc::new(Task {
            id,
            limiter: Arc::new(RateLimiter::new(info.speed_limit_kib * 1024)),
            info: Mutex::new(info),
            segments: Mutex::new(segments.map(Arc::new)),
            cancel: Mutex::new(CancellationToken::new()),
            runner: Mutex::new(None),
            pending: AtomicBool::new(false),
            unlisted: AtomicBool::new(false),
            grow: tokio::sync::Notify::new(),
            video: video::Live::default(),
            torrent: Mutex::new(TorrentView::default()),
            missing: AtomicBool::new(false),
            joining: Mutex::new(None),
            meter: Mutex::default(),
        })
    }

    pub fn status(&self) -> Status {
        self.info.lock().unwrap().status
    }

    pub fn set_status(&self, status: Status) {
        self.info.lock().unwrap().status = status;
    }

    /// Its parts are being put together into its file, `done` of the way (0 to 1; 1 when how far
    /// can't be told); None once they aren't.
    pub fn set_joining(&self, done: Option<f64>) {
        *self.joining.lock().unwrap() = done.map(|d| d.clamp(0.0, 1.0));
    }

    pub fn joining(&self) -> Option<f64> {
        *self.joining.lock().unwrap()
    }

    pub fn is_torrent(&self) -> bool {
        self.info.lock().unwrap().torrent.is_some()
    }

    /// Bytes received so far (what progress and time left go by).
    pub fn downloaded(&self) -> u64 {
        let info = self.info.lock().unwrap();
        if info.status == Status::Completed
            && let Some(size) = info.size {
                return size;
            }
        if let Some(video) = &info.video {
            // the parts in, and what arrived of the one under way (none while yt-dlp downloads it)
            let done = video.done;
            drop(info);
            return done + self.segments.lock().unwrap().as_ref().map_or(0, |s| s.total_received());
        }
        if let Some(torrent) = &info.torrent {
            return torrent.have;
        }
        drop(info);
        self.segments.lock().unwrap().as_ref().map_or(0, |s| s.total_received())
    }

    /// What the speed goes by: what arrived, or for a torrent, what arrived from its peers
    /// (its checked total grows a whole piece at a time).
    fn transferred(&self) -> u64 {
        if self.is_torrent() { self.torrent.lock().unwrap().fetched } else { self.downloaded() }
    }

    pub fn speed(&self) -> f64 {
        self.meter.lock().unwrap().speed
    }

    pub fn waiting(&self) -> bool {
        self.meter.lock().unwrap().waiting
    }

    /// Update the speed from a 2-second sliding window (called 10 times a second).
    pub fn tick(&self, now: Instant) {
        let total = self.transferred();
        let downloading = self.status() == Status::Downloading && self.joining().is_none();
        let speed = {
            let mut meter = self.meter.lock().unwrap();
            if downloading {
                meter.sample(now, total);
            } else {
                *meter = Meter::default();
            }
            meter.speed
        };
        if let Some(map) = self.segments.lock().unwrap().as_ref() {
            map.set_speed(speed / map.active_count().max(1) as f64);
        }
    }

    pub fn eta(&self) -> Option<f64> {
        let size = self.info.lock().unwrap().size?;
        let speed = self.meter.lock().unwrap().steady;
        (speed > 0.0).then(|| size.saturating_sub(self.downloaded()) as f64 / speed)
    }

    /// Record the first error and stop every connection.
    pub fn fail(&self, message: &str) {
        let mut info = self.info.lock().unwrap();
        if info.error.is_none() {
            info.error = Some(message.to_string());
        }
        drop(info);
        self.cancel.lock().unwrap().cancel();
    }

    pub fn pause(&self) {
        self.cancel.lock().unwrap().cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn outage_clears_the_estimate_until_data_returns() {
        let mut m = Meter::default();
        let start = Instant::now();
        for i in 0..=100 {
            m.sample(start + Duration::from_millis(i * 100), 100 * i.min(20));
            if i == 20 { assert!((m.steady - 1000.0).abs() < 0.1); }
            if i >= 40 { assert_eq!((m.speed, m.steady), (0.0, 0.0)); }
            assert_eq!(m.waiting, i >= 60);
        }
        m.sample(start + Duration::from_millis(10100), 2050);
        assert!(!m.waiting);
        assert!((m.steady - 500.0).abs() < 0.1);
        m.sample(start + Duration::from_millis(10200), 0);
        assert_eq!(m.steady, 0.0);
    }
}
