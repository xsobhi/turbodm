<div align="center">

<img src="data/turbodm.svg" width="96" height="96" alt="TurboDM's icon">

# Turbo Download Manager (TurboDM)

**Fast, IDM-style downloads on Linux and Windows: up to 32 connections, resume after reboots, your browser's cookies.**

[![Latest release](https://img.shields.io/github/v/release/xsobhi/turbodm?label=release&color=35a854)](https://github.com/xsobhi/turbodm/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/xsobhi/turbodm/total?color=35a854)](https://github.com/xsobhi/turbodm/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-35a854)](LICENSE)
[![Chrome Web Store users](https://img.shields.io/chrome-web-store/users/enaaoegoakgmcdbhepcoflfmpeodipob?label=Chrome%20Web%20Store%20users&color=35a854)](https://chromewebstore.google.com/detail/enaaoegoakgmcdbhepcoflfmpeodipob)
[![Written in Rust](https://img.shields.io/badge/written%20in-Rust-b7410e?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Platforms: Linux | Windows](https://img.shields.io/badge/platforms-Linux%20%7C%20Windows-35a854)](#install)

**[Download](https://github.com/xsobhi/turbodm/releases/latest)** &nbsp;·&nbsp;
**[Install with apt](#with-apt-ubuntu-mint-debian)** &nbsp;·&nbsp;
**[Add to Chrome](https://chromewebstore.google.com/detail/enaaoegoakgmcdbhepcoflfmpeodipob)**<br>
<sub>The Chrome Web Store extension also works in Brave, Edge and Vivaldi (YouTube aside, see
<a href="#browser-extension">Browser extension</a>); Firefox's signed add-on comes with TurboDM.</sub>

<img src="docs/demo.gif" alt="TurboDM on Linux: a link is added, Start download is pressed, and 16 connections fill in the file">

<sub>TurboDM 1.12.1 on Linux (GTK4, Linux Mint's Mint-Y theme): a real-time recording of a link being
added and downloaded over 16 connections.</sub>

</div>

**Turbo Download Manager** (TurboDM for short) is a fast, multi-connection download manager for Linux and Windows — in the spirit of Internet Download Manager —
written in Rust with a native interface on each system (GTK4 on Linux, Win32 on Windows) that looks
the same on both: Linux Mint's clean Mint-Y style, in its green, plus a browser extension that hands
downloads over from Firefox, Chrome, Brave and Chromium **with their cookies**, so links that only
work while you're logged in keep working.

![Main window](docs/main-window.png)

| Per-download window (opens when a download starts) | Download file info / Download complete |
|---|---|
| ![Progress window](docs/progress-window.png) | ![Download file info dialog](docs/add-dialog.png) ![Download complete dialog](docs/complete-dialog.png) |

<details>
<summary>Preferences, and TurboDM on Linux</summary>

![Preferences](docs/preferences.png)

![TurboDM on Linux Mint](docs/linux-main-window.png)

</details>

*(Screenshots from Windows 10; the recording at the top is from Linux.)*

## Features

- **Up to 32 connections per download** with IDM-style **dynamic segmentation**: when a connection
  finishes its part it takes over half of the largest part still downloading, so every connection
  stays busy. Like IDM, it only does so while that half is still worth a new connection at the
  current speed (a couple of seconds of work); near the end the busy connections just finish up —
  unless one of them is so slow it would hold up the end: a free connection then takes over the
  share of its rest that makes both finish together, and a connection that never got its first
  byte (a hung connect or handshake) has its part taken over after 8 seconds.
- **Detects per-server connection limits.** Many servers refuse more than a few connections per IP
  (`HTTP 429`/`503`, or silently dropping them). Extra connections then retire and the working ones
  take over their parts — the download never stalls or fails because of it. Default is 8
  connections, like IDM. A server's `Retry-After` is respected, retries are spread out with a
  little randomness, and a busy server or dropped connection on the very first request is retried
  rather than failing the download.
- **Pause / resume that survives restarts, crashes and power cuts.** Progress is saved
  continuously, but only for data already flushed to the disk, so a resumed file never has holes.
  Resuming checks the server still has the same file — its size, its strong ETag or Last-Modified,
  and the bytes just before where it goes on, read again and compared — and starts over if not.
  A size that changes in the middle of a download stops it instead of mixing two files.
- **Checksums.** A file whose server gives its SHA-256/SHA-512 (`Repr-Digest`, `Digest`) is checked
  when it's done; from the command line you can give one yourself (`--sha256 …`). A damaged file is
  never kept under its name.
- **Checks the disk first**: not enough free space, or a file over 4 GB for a FAT32 USB stick, is
  said before downloading, not after an hour.
- **Browser integration** (Firefox, Chrome, Brave, Chromium): catches downloads and passes the
  **exact cookies, referrer and user-agent** the browser used (private windows and containers
  included), adds *Download with TurboDM* to the right-click menu, and lets the browser keep the
  download if TurboDM can't be reached. In Firefox, downloads are recognised from the server's
  response headers and taken over *before* Firefox saves anything — no half-finished copy, no
  entry in its download list, and tabs opened just for the download close themselves. Files saved
  with the browser's *Save … As* go to the folder you picked there. Talks
  through the browsers' native-messaging channel and a user-only Unix socket — no network port is
  opened.
- **Starts before you click Start**, like IDM: while the *Download file info* dialog is open the
  download quietly begins on a single connection, so it's already connected when you press
  *Start* — then every connection joins in without reconnecting. *Cancel* deletes what was
  fetched; you can turn this off in Preferences. A small file may be finished before you decide:
  it's then moved to the name and folder you chose when you press *Start*. The dialog has one
  *Save to* path (type it, or pick it with the folder button), and uses the number of connections
  from Preferences.
- **Videos from web pages**, like IDM's *Download this video*: for YouTube, Facebook, Instagram,
  TikTok, X, Vimeo, Bilibili, Reddit, Dailymotion, Twitch and the other sites
  [yt-dlp](https://github.com/yt-dlp/yt-dlp) knows (or any page with a `<video>`), the *Download video*
  dialog shows the video's title, its qualities with their sizes, and a format: MP4, WebM or MKV, or
  the sound alone as MP3, M4A or Opus. TurboDM downloads direct streams on multiple connections
  and uses FFmpeg to join video and audio. For HLS it uses yt-dlp to fetch and retry fragments.
  You can also paste an M3U8 or DASH playlist URL into *Add URL*.
- **Stream detection** in browser extension 1.6.0. Start playback, then use the video button.
  The extension looks for playlists in that frame, including streams with a blob player or a
  playlist identified by its response type. When only consecutive numbered TS segments are
  visible, *Save played TS parts (partial)* saves up to 512 observed parts as a partial clip.
  Seeking can leave gaps. Reload the page and play continuously to capture a new sequence.
  This fallback needs unencrypted MPEG-TS files accessible without cookies.
- **Video helpers.** On Windows, TurboDM offers to install yt-dlp and FFmpeg. On Ubuntu you
  can install them with `sudo apt install yt-dlp ffmpeg`. TurboDM checks downloaded helpers
  against their release checksums and can replace a broken yt-dlp in its own data folder.
  For YouTube, use a current Deno or Node.js runtime and restart TurboDM after installing it.
  If YouTube requests sign-in, open the video in your signed-in browser and use the full
  extension's video button.
- **Queue** with a limit on simultaneous downloads, and a **global speed limit**.
- **Scheduler**, like IDM's (Options → Scheduler; Preferences on Linux): start the queue at a set time on the days you
  tick, or once on a date; optionally stop it at another time (past midnight is fine), and sleep
  or shut down once its downloads are done (after a 30-second countdown you can cancel).
- **Categories**: Video, Music, Documents, Compressed, Programs and Images go to their own sub-folders.
- **Main window with a sidebar**: downloads by state (all, downloading, unfinished, completed) and
  by category, with counts and the free space on the download disk; a toolbar for resume/pause
  (all), clearing finished downloads and opening the download folder; search (Ctrl+F) and sortable
  columns.
- **Refresh download address** for expired links, keeping the progress.
- **A window per download, like IDM's**, opening when a download starts or resumes (from the
  browser or the app): *Download status* with a live map of every connection's segment and a
  per-connection list, a *Speed limiter* for just that download, and *Options on completion* —
  open the file, or put the computer to sleep / shut it down (after a 30-second countdown you can
  cancel). If data stops arriving, the remaining time clears and *Waiting for data* appears.
  A **Finishing download** window shows assembly or verification before **Download complete**.
  Ordinary files are written in place, so this step can be very quick. For a merged video the
  window follows FFmpeg progress when available.
- Optional **clipboard catching** of download links, **desktop notifications**, **tray icon**
  (on Linux panels with a tray; otherwise closing the window minimizes it while downloading).
- The installed TurboDM **starts with the computer in the notification area**, with no window
  (`turbodm --tray`; Options → General, on by default: *Start with Windows*, or on Linux *Start when
  you log in*).
- **The same on Linux and Windows**: the same windows, menus (Tasks, File, Downloads, View, Help) and
  dialogs, and the same looks (Options → Look: Mint-Y, Windows 11 and 10, Ubuntu, GNOME, KDE,
  Nord, Dracula… light and dark, and your own colours).
- Servers that reject a browser user-agent (anti-bot checks comparing it with the TLS fingerprint)
  are retried with TurboDM's own honest one.
- **Command line**: `turbodm get URL -c 16 -d ~/Downloads` (also `-o NAME`, `--sha256 HASH`,
  `--limit KiB/s`, `--referer`, `--cookie`, `--user-agent`), and `turbodm video URL -q 720p -f WebM`
  (`-q MP3`, `--list` shows the qualities).

### One look on Linux and Windows

Both follow Linux Mint's Mint-Y theme: light grey chrome, white lists, Mint's green for the
selection, buttons and progress, and its Ubuntu font (bundled, under the Ubuntu Font Licence).
On Windows, TurboDM draws it itself, so it matches rather than looking like a port:

- its own title bars on every window (as GTK's header bars), with Windows' snapping, resizing and
  shadow kept
- text and shapes drawn with Direct2D and DirectWrite: smooth, antialiased, ClearType text, the
  same shapes as on Linux, and not snapped to the pixel grid
- 3D icons for the toolbar and the sidebar (rounded tiles in colour, with Fluent UI symbols), and
  programs, installers and shortcuts show their own icons in the list
- smooth resizing: each window is drawn in one pass into a buffer and shown at once, and its
  controls move together

On Windows, *Options → Look* changes it, at once on every window: Mint-Y, Mint-Y Dark, Mint-X,
Windows 11 and Windows 10 (light and dark, with Windows' title bar buttons and selection), Ubuntu,
GNOME, KDE Breeze (light and dark), elementary OS, Pop!_OS, Manjaro, Arch, Nord, Dracula,
Catppuccin and Solarized, and your own accent, background and text colours over any of them.

### Fast by design

- Rust + tokio: 32 connections without 32 OS threads; reqwest forced to **HTTP/1.1 with one TCP
  connection per segment** (HTTP/2 would squeeze them into a single connection).
- Data is written **straight into its final position** in a preallocated file — no merge step.
- ~9 MB binary; the window is on screen in about 0.1 s. Nothing starts at login.

## Install

Download the latest version from the [releases page](https://github.com/xsobhi/turbodm/releases/latest):

| System | File |
|---|---|
| **Windows 10/11** (64-bit) | `TurboDM-…-windows-x64-setup.exe` — installs for all users and updates itself. Or the `-portable.zip`. |
| **Ubuntu 24.04+, Linux Mint 22+, Debian 13+** | `turbodm_…_amd64.deb` (`arm64` for ARM). Double-click it, or `sudo apt install ./turbodm_…_amd64.deb`. |
| **Fedora 40+, openSUSE Tumbleweed** | `turbodm-…x86_64.rpm` (`aarch64` for ARM): `sudo dnf install ./turbodm-….rpm` |

### With apt (Ubuntu, Mint, Debian)

```sh
sudo curl -fsSLo /usr/share/keyrings/turbodm-archive-keyring.gpg https://xsobhi.github.io/turbodm/turbodm-archive-keyring.gpg
sudo curl -fsSLo /etc/apt/sources.list.d/turbodm.sources https://xsobhi.github.io/turbodm/turbodm.sources
sudo apt update
sudo apt install turbodm        # or: sudo apt install tdm
```

Updates then arrive with your system updates. (Installing the `.deb` from the releases page sets
this up for you too, like Chrome and VS Code do.)

### From source (Linux)

Requirements: Rust ([rustup.rs](https://rustup.rs)), GTK4 development files and pkg-config
(`sudo apt install libgtk-4-dev pkg-config build-essential` on Debian/Ubuntu/Mint).

```sh
git clone https://github.com/xsobhi/turbodm.git
cd turbodm
./install.sh      # builds, installs to ~/.local, registers the browser connector
```

Remove with `./uninstall.sh` (add `--purge` to also delete your download list and settings).

### Browser extension

The extension comes with TurboDM, in:

- `/usr/share/turbodm/extension/` with the `.deb`/`.rpm` packages
- `~/.local/share/turbodm/extension/` with `install.sh`
- on Windows, the `extension` folder where TurboDM is installed (Start menu → *TurboDM* →
  *Browser extension folder*)

TurboDM connects itself to the browsers when it starts (`turbodm --register` does it by hand).
On Windows, the first time it starts, Firefox asks to add the signed extension, and Chrome, Edge
and Brave ask by themselves to turn on the one from the Chrome Web Store
([docs/extension-stores.md](docs/extension-stores.md)).

The Chrome Web Store doesn't allow extensions that download YouTube videos, so its copy leaves
YouTube out; everything else works with it. For YouTube in Chrome, Edge and Brave, add the full
extension by hand (TurboDM's *Help → YouTube in your browser* shows how, with pictures); where both
are on, the store's copy steps aside:

- **Chrome / Brave / Chromium / Edge**: open `chrome://extensions` (or `brave://extensions`), turn on
  *Developer mode*, click *Load unpacked* and pick the `chrome` folder from above.
- **Firefox**: release builds only install extensions signed by Mozilla. For a quick try, open
  `about:debugging#/runtime/this-firefox` → *Load Temporary Add-on* →
  `firefox/manifest.json` from the folder above (removed when Firefox restarts).
  For a permanent install, sign it for free as a self-distributed add-on with
  [web-ext](https://extensionworkshop.com/documentation/develop/web-ext-command-reference/#web-ext-sign):
  `npx web-ext sign --channel=unlisted --source-dir dist/firefox --api-key=… --api-secret=…`
  and open the resulting `.xpi` in Firefox.

The popup lets you switch catching on/off, set a minimum file size and list sites to leave alone.

## Using it

| Action | How |
|---|---|
| Add a link | `+` button or **Ctrl+N** (a copied link is pasted in automatically) |
| Resume / pause selected | **Ctrl+R** / **Ctrl+P** |
| Remove from list | **Delete** (right-click → *Delete with file* also removes it from disk) |
| Progress details | **Ctrl+I** or double-click a running download |
| Expired link | right-click → *Refresh download address…* |
| Preferences | **Ctrl+,** |

Debug connection behaviour with `TURBODM_DEBUG=1 turbodm get URL`.

## Privacy

Cookies from the browser are only sent to the server of the download they came with. TurboDM has no
telemetry. Besides your downloads, it only asks GitHub for the latest release (at start and once a
day) to tell you about updates; turn *Check for updates* off in Preferences to stop that. For videos
it fetches yt-dlp and FFmpeg from their GitHub releases once you agree, and checks for newer ones
(yt-dlp every few days, FFmpeg monthly); yt-dlp talks to the video's site, with the browser's
cookies for that site only when the site asks for them (YouTube) or from the start (other sites).

## Development

```sh
cargo test --release     # unit tests + end-to-end engine tests against a local HTTP server
node --test tests/streams.mjs  # browser stream detection
python3 tests/hls.py target/release/turbodm  # local HLS and network stalls, needs yt-dlp, ffmpeg and ffprobe
TURBODM_HOME=/tmp/tdm-test cargo test --release --test video -- --ignored --test-threads 1
                         # videos with yt-dlp and a real site (needs the network)
```

To try a build without touching your own downloads, settings or browser setup, give it a folder of
its own: `TURBODM_HOME=/tmp/tdm-test turbodm` (its own settings, list and instance; it doesn't
register with the browsers). On Windows, `TURBODM_OFFSCREEN=1` also opens its windows off the screen
without taking the keyboard, for automated screenshots and tests while you use the computer.

Icons: `python3 tools/icons.py` draws the toolbar's and sidebar's icons, the app's icon (`.svg`,
`.ico`) and the extension's (needs [resvg](https://github.com/linebender/resvg)), and
`python3 tools/installer-art.py` the Windows installer's pictures from it.

```
src/engine/   segmentation, connections, task runner, manager, persistence (no GUI)
src/engine/video/  videos from web pages: yt-dlp, FFmpeg, qualities, progress
src/ipc/      extension ↔ app: native-messaging host, Unix socket / named pipe client/server
src/register.rs  registers the native-messaging host (manifests; registry on Windows)
packaging/    .deb/.rpm files, Windows installer (Inno Setup), apt repository script
src/ui/       GTK4 interface (Linux)
src/win/      Windows interface (Win32 controls, drawn with Direct2D/DirectWrite)
extension/    shared JS + Firefox (MV2) and Chrome (MV3) manifests
```

Every source file is kept under 200 lines.

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when a version tag is
pushed: `git tag -a v1.4.0 -m "notes" && git push origin v1.4.0`. That builds the `.deb`, `.rpm`
and Windows installer, publishes the release, and updates the apt repository on GitHub Pages.

## License

MIT
