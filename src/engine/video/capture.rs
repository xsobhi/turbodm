//! Fallback for players without an accessible playlist. Only an explicit click on
//! the partial-clip option sends a sequence. Do not infer missing URLs or keys.
use super::{Output, Source, VideoJob, filename};
use crate::engine::{AddRequest, task::Task};
use reqwest::Url;
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;

fn sequence(url: &Url) -> Option<(&str, u64)> {
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let path = url.path();
    if !path.to_ascii_lowercase().ends_with(".ts") { return None; }
    let stem = &path[..path.len() - 3];
    let prefix = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    Some((prefix, stem[prefix.len()..].parse().ok()?))
}

pub fn request(urls: &[String], title: &str, referrer: &str, ua: &str) -> Option<AddRequest> {
    if !(2..=512).contains(&urls.len()) { return None; }
    let first = Url::parse(&urls[0]).ok()?;
    let (prefix, from) = sequence(&first)?;
    let mut sources = Vec::new();
    for (i, address) in urls.iter().enumerate() {
        let url = Url::parse(address).ok()?;
        if url.origin() != first.origin() || sequence(&url)? != (prefix, from.checked_add(i as u64)?) {
            return None;
        }
        sources.push(Source {
            format_id: format!("ts{i}"), url: address.clone(), protocol: url.scheme().into(), ext: "ts".into(),
            ..Default::default()
        });
    }
    let job = VideoJob {
        format: "ts".into(), output: Output::Ts, quality: format!("Partial clip · {} parts", urls.len()),
        title: title.into(), sources, ..Default::default()
    };
    let name = format!("{} - partial.ts", super::names::stem(&filename(title, "ts")));
    Some(AddRequest {
        url: urls[0].clone(), filename: Some(name), video: Some(job), referrer: Some(referrer.into()),
        user_agent: Some(ua.into()), connections: Some(1), start: true, ..Default::default()
    })
}

/// Packet-aligned MPEG-TS can be concatenated directly. Reject encrypted data,
/// error pages and truncated packets. Keep the sources on interruption.
pub(super) fn join(task: &Task, cancel: &CancellationToken, parts: &[PathBuf], target: PathBuf)
    -> Result<Option<PathBuf>, String>
{
    // An abrupt shutdown may have left an incomplete assembly. Start a new
    // file without opening or trusting the previous one.
    let temp = crate::util::unique_path(&target.with_extension(format!("temp.{}.ts", task.id)));
    let mut output = File::create_new(&temp).map_err(|e| e.to_string())?;
    let result = (|| {
        let mut buf = vec![0; 188 * 1024];
        for (i, part) in parts.iter().enumerate() {
            let mut input = File::open(part).map_err(|e| e.to_string())?;
            let mut left = input.metadata().map_err(|e| e.to_string())?.len();
            if left == 0 || left % 188 != 0 { return Err("Not a complete MPEG-TS segment".into()); }
            while left > 0 {
                if cancel.is_cancelled() { return Ok(None); }
                let n = left.min(buf.len() as u64) as usize;
                input.read_exact(&mut buf[..n]).map_err(|e| e.to_string())?;
                if buf[..n].as_chunks::<188>().0.iter().any(|p| p[0] != 0x47 || p[3] & 0xc0 != 0) {
                    return Err("Cannot join encrypted or invalid TS parts".into());
                }
                output.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                left -= n as u64;
            }
            task.set_joining(Some((i + 1) as f64 / parts.len() as f64));
        }
        output.sync_all().map_err(|e| e.to_string())?;
        drop(output);
        std::fs::rename(&temp, &target).map_err(|e| e.to_string())?;
        for part in parts { let _ = std::fs::remove_file(part); }
        Ok(Some(target))
    })();
    if !matches!(result, Ok(Some(_))) { let _ = std::fs::remove_file(temp); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_contiguous_rendition() {
        let check = |next: &str| request(&["https://a.example/hd/001.ts?x=1".into(), next.into()], "title", "", "");
        assert!(check("https://a.example/hd/002.ts?x=2").is_some());
        for other in ["https://a.example/hd/003.ts", "https://a.example/sd/002.ts",
                      "https://b.example/hd/002.ts", "file:///hd/002.ts"] {
            assert!(check(other).is_none());
        }
    }
}
