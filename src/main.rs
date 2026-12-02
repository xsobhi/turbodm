//! TurboDM entry point.
//!
//!   turbodm                     open the window (or show the running one)
//!   turbodm URL...              add downloads, magnet links, .torrent files (to the running TurboDM)
//!   turbodm --background        start hidden in the tray (used by the browser)
//!   turbodm --tray              start hidden in the tray and stay there (Windows sign-in)
//!   turbodm --native-host       browser native-messaging host
//!   turbodm --register          (re)connect the browser extension; --unregister undoes it
//!   turbodm get URL [-c N] [-d DIR]   download in the terminal, no window; also [-o NAME]
//!       [--sha256 HASH|--sha512 HASH] [--limit KiB/s] [--referer URL] [--cookie C] [--user-agent UA]
//!   turbodm video URL [-q 720p|MP3] [-f MP4|WebM|MKV] [--list]   a video from a web page, the same way

#![cfg_attr(windows, windows_subsystem = "windows")] // no console window behind the app

mod cli;
#[cfg(not(windows))]
mod ui; // GTK
#[cfg(windows)]
mod win; // Windows' own controls
#[cfg(windows)]
use win as ui;

use turbodm::ipc::{self, Message};

/// A link, a magnet link or a .torrent file (made absolute: the running TurboDM that gets it
/// may be in another folder).
fn download_arg(arg: &str) -> Option<String> {
    use turbodm::engine::torrent::is_torrent;
    if arg.starts_with("http://") || arg.starts_with("https://") || arg.starts_with("magnet:") {
        return Some(arg.to_string());
    }
    let local = is_torrent(arg, None) && std::path::Path::new(arg).is_file();
    local.then(|| std::path::absolute(arg).map_or(arg.to_string(), |p| p.display().to_string()))
}

fn is_native_host_call(args: &[String]) -> bool {
    // Chrome passes the caller's origin; Firefox passes the manifest path and addon id.
    args.first().is_some_and(|a| {
        a == "--native-host" || a.starts_with("chrome-extension://") || a.ends_with(".json")
    })
}

/// Windows: print to the terminal we were started from (the app itself has no console).
#[cfg(windows)]
fn attach_console() {
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    // SAFETY: plain Win32 call; failing (no parent console) is fine
    unsafe { AttachConsole(u32::MAX) };
}

#[cfg(not(windows))]
fn attach_console() {}

/// macOS: GTK's data (settings schemas, icons, image loaders) comes in TurboDM.app's
/// Contents/Resources (packaging/macos/bundle.sh).
#[cfg(target_os = "macos")]
fn use_app_bundle() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(contents) = exe.parent().filter(|d| d.ends_with("Contents/MacOS")).and_then(|d| d.parent()) else { return };
    let resources = contents.join("Resources");
    let share = resources.join("share");
    // SAFETY: first thing in main, no other threads yet
    unsafe {
        std::env::set_var("XDG_DATA_DIRS", &share);
        std::env::set_var("GSETTINGS_SCHEMA_DIR", share.join("glib-2.0/schemas"));
    }
    // the loaders' list names them by full path: written for where the app is now
    let Ok(list) = std::fs::read_to_string(resources.join("lib/gdk-pixbuf-2.0/loaders.cache.in")) else { return };
    let Some(cache) = dirs::cache_dir().map(|d| d.join("turbodm")) else { return };
    let file = cache.join("loaders.cache");
    let list = list.replace("@RESOURCES@", &resources.to_string_lossy());
    if std::fs::read_to_string(&file).ok().as_deref() != Some(list.as_str()) {
        let _ = std::fs::create_dir_all(&cache);
        let _ = std::fs::write(&file, list);
    }
    // SAFETY: as above
    unsafe { std::env::set_var("GDK_PIXBUF_MODULE_FILE", &file) };
}

fn main() {
    #[cfg(target_os = "macos")]
    use_app_bundle();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("get" | "video" | "--version" | "-V" | "--help" | "-h")) {
        attach_console();
    }
    let code = if is_native_host_call(&args) {
        ipc::native_host::run()
    } else {
        match args.first().map(String::as_str) {
            Some("get") => cli::get(&args[1..]),
            Some("video") => cli::video(&args[1..]),
            Some(flag @ ("--register" | "--unregister" | "--register-system" | "--unregister-system")) => {
                use turbodm::register::*;
                let result = match flag {
                    "--register" => register(),
                    "--unregister" => unregister(),
                    "--register-system" => register_system(), // the installer, for all users
                    _ => unregister_system(),
                };
                match result {
                    Ok(()) => 0,
                    Err(err) => {
                        eprintln!("turbodm {flag}: {err}");
                        1
                    }
                }
            }
            Some("--version" | "-V") => {
                println!("TurboDM {}", turbodm::config::VERSION);
                0
            }
            Some("--help" | "-h") => {
                println!("{}", include_str!("main.rs").lines().skip(2).take(10)
                    .map(|l| l.trim_start_matches("//!")).collect::<Vec<_>>().join("\n"));
                0
            }
            _ => {
                let background = args.iter().any(|a| a == "--background");
                let tray = args.iter().any(|a| a == "--tray");
                let messages = args
                    .iter()
                    .filter_map(|a| download_arg(a))
                    .map(|url| Message::Download {
                        url,
                        filename: None,
                        directory: None,
                        referrer: None,
                        cookies: None,
                        user_agent: None,
                        file_size: None,
                        silent: false,
                    })
                    .collect();
                ui::run(messages, background, tray)
            }
        }
    };
    std::process::exit(code);
}
