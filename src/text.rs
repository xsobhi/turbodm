//! Words shown for downloads, the same in the Linux and Windows interfaces.

use crate::categories::{category_for, is_downloadable};
use crate::engine::segments::Segment;
use crate::engine::torrent::{is_magnet, is_torrent};
use crate::engine::video::{tools, Output, Plan, VideoInfo, Want};
use crate::engine::{Snapshot, Status};
use crate::util::{filename_from_url, human_eta, human_size, human_speed};

/// What a download says while its parts, all in, are put together into its file: "Putting the
/// parts together…" (a video's own words: "Putting the video and sound together…").
pub fn joining_text(s: &Snapshot) -> &'static str {
    s.activity.unwrap_or("Putting the parts together…")
}

/// A download's status column: progress while it runs, why it stopped otherwise.
pub fn status_text(snap: &Snapshot) -> String {
    if let Some(done) = snap.joining {
        let doing = joining_text(snap);
        return if done < 1.0 { format!("{doing} {:.0}%", done * 100.0) } else { doing.into() };
    }
    let pct = snap.progress.map(|p| format!("{:.1}%", p * 100.0));
    match (snap.status, snap.activity) {
        (status, Some(doing)) if status.is_active() => doing.into(), // a video: "Looking for the video…"
        (Status::Downloading, _) => pct.unwrap_or_else(|| human_size(Some(snap.downloaded))),
        (Status::Paused, _) => pct.map_or("Paused".into(), |p| format!("Paused · {p}")),
        (Status::Error, _) => format!("Error: {}", snap.error.as_deref().unwrap_or("unknown")),
        (Status::Completed, _) if snap.missing => "File missing".into(), // moved or deleted outside TurboDM
        (Status::Completed, _) if snap.torrent.as_ref().is_some_and(|t| t.seeding) => "Complete · sharing".into(),
        (Status::Connecting, _) if snap.torrent.is_some() => torrent_stage(snap).into(),
        (other, _) => other.label().into(),
    }
}

/// The progress window's "Status" line.
pub fn status_line(s: &Snapshot) -> String {
    match (s.status, &s.error, s.activity) {
        (Status::Error, Some(e), _) => format!("Error: {e}"),
        _ if s.joining.is_some() => joining_text(s).into(),
        (status, _, Some(doing)) if status.is_active() => doing.into(), // a video: "Looking for the video…"
        (Status::Downloading, ..) if s.torrent.is_some() => "Receiving data from peers…".into(),
        (Status::Downloading, ..) => "Receiving data…".into(),
        (Status::Connecting, ..) if s.torrent.is_some() => torrent_stage(s).into(),
        (status, ..) => status.label().into(),
    }
}

/// What a torrent that isn't downloading yet is busy with.
fn torrent_stage(s: &Snapshot) -> &'static str {
    match (&s.torrent, s.size) {
        (Some(t), _) if t.checking => "Checking what's on disk…",
        (_, None) if is_magnet(&s.url) => "Getting the torrent's details from peers…",
        (_, None) => "Reading the torrent file…",
        _ => "Looking for peers…",
    }
}

/// A torrent's peers, while it runs: "12 connected (of 85 found)".
pub fn peers_text(s: &Snapshot) -> String {
    match &s.torrent {
        Some(t) if s.status.is_active() => format!("{} connected (of {} found)", t.peers, t.known_peers),
        Some(t) if t.seeding => "Sharing with others".into(),
        _ => String::new(),
    }
}

/// The add dialog's line about a torrent it looked up: what's in it, or what it's waiting for.
pub fn torrent_info(s: &Snapshot) -> String {
    match (s.status, s.size, &s.torrent) {
        (Status::Error, _, _) => format!("Couldn't open the torrent: {}", s.error.as_deref().unwrap_or("unknown error")),
        (_, Some(size), Some(t)) => {
            let files = if t.file_count == 1 { "1 file".to_string() } else { format!("{} files", t.file_count) };
            format!("Torrent: {}   ·   {files}", human_size(Some(size)))
        }
        _ => status_line(s),
    }
}

/// The transfer rate. While downloading it always says something: "0 B/s" when nothing is
/// arriving at the moment, instead of a blank that looks like the download is stuck.
pub fn rate_text(s: &Snapshot) -> String {
    if s.joining.is_some() {
        return String::new(); // all in: nothing is arriving any more, nor should it
    }
    match (s.status, human_speed(s.speed)) {
        (Status::Downloading, speed) if speed.is_empty() => "0 B/s".into(),
        (_, speed) => speed,
    }
}

/// Time left; while downloading, "Unknown" until it can be worked out.
pub fn eta_text(s: &Snapshot) -> String {
    if s.joining.is_some() {
        return String::new();
    }
    if s.waiting { return "—".into(); }
    match (s.status, human_eta(s.eta)) {
        (Status::Downloading, eta) if eta.is_empty() => "Unknown".into(),
        (_, eta) => eta,
    }
}

/// What one connection (segment) is doing, for the connections list.
pub fn connection_info(seg: &Segment, status: Status) -> &'static str {
    if seg.finished() {
        "Complete"
    } else if seg.active {
        if status == Status::Connecting { "Connecting…" } else { "Receiving data…" }
    } else if status.is_active() {
        "Waiting for a free connection"
    } else {
        status.label()
    }
}

/// What one part of a video download (its video, its sound) is doing, for the connections list.
pub fn part_info(index: usize, s: &Snapshot) -> String {
    let what = match (s.segments.len(), index) {
        (2, 0) => "Video",
        (2, _) => "Sound",
        _ if s.video.as_deref().is_some_and(|q| q.starts_with("Audio")) => "Sound",
        _ => "Video and sound",
    };
    let seg = &s.segments[index];
    let doing = if seg.finished() {
        "Complete"
    } else if seg.active {
        "Receiving data…"
    } else if s.status.is_active() {
        "Next"
    } else {
        s.status.label()
    };
    format!("{what}  ·  {doing}")
}

/// "documents", "videos"…: the kind of file, for "Always save documents to this folder".
pub fn kind_words(filename: &str) -> &'static str {
    match category_for(filename) {
        "Video" => "videos",
        "Music" => "music",
        "Documents" => "documents",
        "Compressed" => "archives",
        "Programs" => "programs",
        "Images" => "images",
        _ => "other files",
    }
}

/// Under a finished download's name: "1.20 MB · Video · took 4s".
pub fn finished_line(s: &Snapshot) -> String {
    let kind = if s.category == "General" { "Other" } else { s.category };
    let took = s.completed.map(|done| human_eta(Some(done.saturating_sub(s.added) as f64))).filter(|t| !t.is_empty());
    let mut parts = vec![human_size(s.size), kind.to_string()];
    parts.extend(took.map(|t| format!("took {t}")));
    parts.join("  ·  ")
}

/// A copied link worth offering to download (clipboard monitoring): to a file, to a .torrent
/// file, or a magnet link.
pub fn looks_like_file_link(text: &str) -> bool {
    let web = (text.starts_with("http://") || text.starts_with("https://")) && !text.contains(char::is_whitespace);
    (web && (is_downloadable(&filename_from_url(text)) || is_torrent(text, None))) || is_magnet(text)
}

/// A video found on a page, under the Add dialog's fields: "Caminandes 2  ·  2:26  ·  YouTube".
pub fn video_title_line(found: &VideoInfo) -> String {
    let mut parts = vec![found.title.clone()];
    if let Some(d) = found.duration.map(|d| d.round() as u64) {
        parts.push(if d >= 3600 { format!("{}:{:02}:{:02}", d / 3600, d / 60 % 60, d % 60) }
                   else { format!("{}:{:02}", d / 60, d % 60) });
    }
    if !found.site.is_empty() {
        parts.push(found.site.clone());
    }
    parts.join("  ·  ")
}

/// Under a video's title: what the quality picked takes.
pub fn video_hint(plan: &Plan) -> String {
    let size = plan.size.map(|s| format!("about {}", human_size(Some(s)))).unwrap_or_else(|| "not known yet".into());
    if plan.needs_ffmpeg() && tools::ffmpeg().is_none() {
        return if tools::CAN_FETCH_FFMPEG { format!("Size: {size}  ·  needs FFmpeg, got when you start") }
               else { tools::NO_FFMPEG.into() };
    }
    match plan.output {
        Output::Mp3 => format!("Size: {size}  ·  the sound, converted to MP3"),
        Output::Single if plan.sources.len() == 1 && matches!(plan.want, Want::Sound(_)) => {
            format!("Size: {size}  ·  the sound as the site sends it")
        }
        Output::Single => format!("Size: {size}"),
        _ => format!("Size: {size}  ·  video and sound joined into one file"),
    }
}

/// `name` with `ext` instead of its media extension ("a.mp4" → "a.m4a"; "a.b" → "a.b.m4a").
pub fn with_ext(name: &str, ext: &str) -> String {
    const MEDIA: [&str; 11] = ["mp4", "m4a", "webm", "mkv", "mp3", "opus", "ogg", "flv", "3gp", "mov", "aac"];
    let stem = match name.rsplit_once('.') {
        Some((stem, e)) if MEDIA.contains(&e.to_ascii_lowercase().as_str()) => stem,
        _ => name,
    };
    format!("{stem}.{ext}")
}

/// The final window reports what the engine actually knows. Ranged downloads
/// already wrote in place, so a fast flush can finish between two UI refreshes.
pub fn assembly(s: &Snapshot) -> (String, String, f64) {
    let saved = s.status == Status::Completed;
    let heading = if saved {
        if s.video.is_some() { "Video saved" } else if s.segments.len() > 1 { "Parts assembled" } else { "File saved" }
    } else {
        joining_text(s)
    };
    let fraction = if saved { 1.0 } else { s.joining.unwrap_or(1.0) };
    let detail = if fraction < 1.0 {
        format!("{:.0}%", 100.0 * fraction)
    } else if s.segments.len() > 1 {
        format!("{} parts  ·  {}", s.segments.len(), human_size(Some(s.downloaded)))
    } else {
        human_size(Some(s.downloaded))
    };
    (heading.into(), detail, fraction)
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_file_links() {
        assert!(super::looks_like_file_link("https://x.org/a/file.zip"));
        assert!(super::looks_like_file_link("http://x.org/movie.mkv?token=1"));
        assert!(!super::looks_like_file_link("https://x.org/page.html"));
        assert!(!super::looks_like_file_link("not a link.zip"));
        assert!(super::looks_like_file_link("https://x.org/ubuntu.iso.torrent"));
        assert!(super::looks_like_file_link("magnet:?xt=urn:btih:dd8255ecdc7ca55fb0bbf81323d87062db1f6d1c&dn=Sintel"));
        assert!(!super::looks_like_file_link(r"C:\Users\me\sintel.torrent")); // a copied path isn't a link
    }

    #[test]
    fn keeps_the_name_changes_the_extension() {
        assert_eq!(super::with_ext("My clip.mp4", "m4a"), "My clip.m4a");
        assert_eq!(super::with_ext("My clip", "mp4"), "My clip.mp4");
        assert_eq!(super::with_ext("v1.2 final", "mp4"), "v1.2 final.mp4");
    }
}
