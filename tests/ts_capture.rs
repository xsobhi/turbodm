//! The browser can offer an explicit partial clip if it only observed TS parts.
//! Exercise the real network, output naming, validation and final commit without yt-dlp.
mod common;

use common::harness::{Env, finished, wait_for};
use std::sync::Arc;
use turbodm::engine::{Status, video::capture};

fn download(test: &str, data: &[u8], valid: bool) {
    let env = Env::new(test);
    let server = common::start(&env.rt, Arc::new(data.to_vec()),
        common::Options { ranges: true, no_length: false, max_conns: 0 }, 0);
    let urls = ["part05.ts?x=5", "part06.ts?x=6"].map(|file| server.url.replace("test.bin", file));
    let manager = env.manager(4);
    let id = manager.add(capture::request(&urls, "Demo", "", "").unwrap());
    let snap = wait_for(&manager, &id, finished);
    assert_eq!(snap.filename, "Demo - partial.ts");
    if valid {
        assert_eq!(snap.status, Status::Completed, "{:?}", snap.error);
        assert_eq!(std::fs::read(&snap.path).unwrap(), data.repeat(2));
    } else {
        assert_eq!(snap.status, Status::Error, "{:?}", snap.error);
        assert!(!snap.path.exists());
    }
    assert!(std::fs::read_dir(&env.dir).unwrap().flatten()
        .all(|e| !e.file_name().to_string_lossy().contains(".temp.")));
}

#[test]
fn joins_only_valid_transport_packets() {
    let mut packet = vec![0; 188];
    packet[..4].copy_from_slice(&[0x47, 0x1f, 0xff, 0x10]);
    download("ts-ok", &packet.repeat(1025), true);
    download("ts-truncated", &packet[..187], false);
    packet[3] |= 0x80;
    download("ts-scrambled", &packet, false);
    download("ts-html", &[b'<'; 188], false);
}
