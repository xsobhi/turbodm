//! The Linux interface (GTK 4), made to look and work as the Windows one (src/win): app
//! lifetime, single instance, IPC messages, notifications.

mod actions;
mod add_dialog;
mod autostart;
mod batch;
mod browsers;
mod center;
mod clipboard;
mod dialogs;
mod finish;
mod frame;
mod item;
mod launch;
mod list;
mod looks;
mod menus;
mod power;
mod progress;
#[cfg(target_os = "linux")]
mod queue;
#[cfg(not(target_os = "linux"))]
mod queue {
    pub fn start(_ctx: &std::rc::Rc<super::Ctx>) {}
    pub fn update(_ctx: &super::Ctx) {}
}
mod refresh;
mod scheduler;
mod settings;
mod sidebar;
mod style;
mod toolbar;
#[cfg(target_os = "linux")]
mod tray;
#[cfg(not(target_os = "linux"))]
mod tray {
    /// No tray icon here: closing the window while downloading minimizes it.
    pub fn start(_ctx: &std::rc::Rc<super::Ctx>) {}
}
mod update;
mod window;
mod youtube;

use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use turbodm::config::{self, Settings, APP_ID};
use turbodm::engine::{AddRequest, Manager, Snapshot};
use turbodm::ipc::{self, Message};

/// Shared by every part of the UI (GTK thread only).
pub struct Ctx {
    pub app: gtk::Application,
    pub manager: Arc<Manager>,
    pub rt: tokio::runtime::Handle,
    pub win: window::MainWindow,
    pub progress: RefCell<HashMap<String, progress::ProgressWindow>>,
    pub on_done: RefCell<HashMap<String, finish::OnDone>>, // downloads with a progress window
    pub tray: Cell<bool>, // a tray icon is showing (else closing minimizes)
    pub launching: Cell<usize>, // files being handed to the desktop: don't quit yet
    pub update: RefCell<Option<turbodm::update::Release>>, // found while hidden: shown on show()
    pub refreshing: RefCell<Option<(String, gtk::Window)>>, // waiting for a fresh address from the browser
    pub offered_refresh: RefCell<HashSet<String>>,          // expired links already offered a refresh
    from_browser: RefCell<Option<(String, std::time::Instant)>>, // the extension's last link, and when
    pub background: bool, // started by the browser: quit when idle and nothing is shown
}

impl Ctx {
    pub fn show(&self) {
        self.win.window.present();
        window::refresh(self); // the list isn't kept up to date while hidden
    }

    /// Show the main window, and a newer version if one was found meanwhile.
    pub fn show_all(self: &Rc<Self>) {
        self.show();
        update::show_pending(self);
    }

    /// A download request from the browser, the clipboard, or the command line.
    pub fn handle_download(self: &Rc<Self>, req: AddRequest, silent: bool) {
        if !silent && self.manager.settings().show_add_dialog {
            add_dialog::open(self, req);
        } else {
            let id = self.manager.add(AddRequest { start: true, ..req });
            if self.manager.settings().show_progress_window {
                progress::open(self, &id);
            }
        }
    }
}

/// Start the GUI. `messages` are handed to the already-running instance if there is one.
/// `tray`: started at login (Options → General), hidden in the notification area.
pub fn run(messages: Vec<Message>, background: bool, tray: bool) -> i32 {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all()
        .build().expect("runtime"); // network-bound: a few threads are plenty
    let _enter = runtime.enter();
    let listener = match ipc::server::bind(&config::socket_path()) {
        Ok(listener) => listener,
        Err(_) => {
            let messages = if messages.is_empty() && !background && !tray { vec![Message::Show] } else { messages };
            for message in &messages {
                let _ = ipc::client::send(message);
            }
            return 0; // another TurboDM is running and got our request
        }
    };
    // keep the browser extension pointed at this copy of TurboDM, wherever it's installed
    std::thread::spawn(|| {
        if let Err(err) = turbodm::register::register() {
            eprintln!("turbodm: connecting the browser extension: {err}");
        }
    });
    let (manager, events) = Manager::new(Settings::load(), config::downloads_file(), runtime.handle().clone());
    let (to_ui, from_ipc) = async_channel::unbounded::<Message>();
    runtime.spawn(ipc::server::serve(listener, to_ui.clone(), manager.shared.clone()));
    for message in messages {
        let _ = to_ui.try_send(message);
    }
    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE) // single instance is handled by the socket
        .build();
    let hold = RefCell::new(None);
    let rt = runtime.handle().clone();
    let manager_for_app = manager.clone();
    app.connect_activate(move |app| {
        if hold.borrow().is_some() {
            return;
        }
        *hold.borrow_mut() = Some(app.hold()); // keep running while the window is hidden
        let settings = manager_for_app.settings();
        style::apply(&settings.theme, &settings.theme_colors); // (before any window)
        autostart::sync(settings.start_with_system);
        center::all_windows();
        let ctx = Rc::new(Ctx {
            app: app.clone(),
            manager: manager_for_app.clone(),
            rt: rt.clone(),
            win: window::MainWindow::new(app, &settings),
            progress: RefCell::new(HashMap::new()),
            on_done: RefCell::new(HashMap::new()),
            tray: Cell::new(false),
            launching: Cell::new(0),
            update: RefCell::new(None),
            refreshing: RefCell::default(),
            offered_refresh: RefCell::default(),
            from_browser: RefCell::default(),
            background,
        });
        window::setup(&ctx);
        actions::install(&ctx);
        tray::start(&ctx);
        queue::start(&ctx);
        clipboard::start(&ctx);
        update::start(&ctx);
        listen_ipc(&ctx, from_ipc.clone());
        listen_events(&ctx, events.clone());
        if background {
            browsers::mark_offered(&ctx); // the browser started us: its extension works
        } else if !tray {
            ctx.show_all();
            browsers::offer(&ctx);
        }
    });
    // logout/shutdown/kill send SIGTERM: quit properly so downloads are paused and saved
    let quit = to_ui.clone();
    runtime.spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{signal, SignalKind};
            let (Ok(mut term), Ok(mut int)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt()))
                else { return };
            tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
        }
        let _ = quit.send(Message::Quit).await;
    });
    let code = app.run_with_args(&["turbodm"]);
    manager.shutdown();
    runtime.shutdown_timeout(std::time::Duration::from_secs(3));
    code.into()
}

fn listen_ipc(ctx: &Rc<Ctx>, rx: async_channel::Receiver<Message>) {
    let ctx = ctx.clone();
    glib::spawn_future_local(async move {
        while let Ok(message) = rx.recv().await {
            match message {
                Message::Ping => {}
                Message::Show => ctx.show_all(),
                Message::Quit => ctx.app.quit(),
                Message::Download { url, filename, directory, referrer, cookies, user_agent, silent, .. } => {
                    if user_agent.is_some() {
                        browsers::mark_offered(&ctx); // from the extension
                        // (the same link again at once: a second copy of the extension in the
                        // browser, the one loaded by hand and the store's)
                        let now = std::time::Instant::now();
                        let last = ctx.from_browser.replace(Some((url.clone(), now)));
                        if last.is_some_and(|(last, at)| last == url && now - at < std::time::Duration::from_secs(3)) {
                            continue;
                        }
                    }
                    let directory = directory.filter(|d| d.is_absolute());
                    let req = AddRequest { url, filename, directory, referrer, cookies, user_agent, ..Default::default() };
                    // (a download waiting for a fresh address takes it: IDM's "Refresh download address")
                    if !refresh::take(&ctx, &req) {
                        ctx.handle_download(req, silent);
                    }
                }
                Message::TsParts { urls, title, referrer, user_agent } => {
                    if let Some(req) = turbodm::engine::video::capture::request(&urls, &title, &referrer, &user_agent) {
                        ctx.handle_download(req, true);
                    }
                }
                Message::VideoPeek { url, referrer, cookies, user_agent } => {
                    let headers = turbodm::engine::http::Headers { user_agent, referrer, cookies, extra: vec![] };
                    turbodm::engine::video::look_ahead(&ctx.manager.shared, &ctx.rt, url, headers);
                }
                Message::VideoQualities { .. } => {} // (answered by the IPC server: the helpers are here)
                Message::Video { url, referrer, cookies, user_agent, silent, choice } => {
                    if user_agent.is_some() {
                        browsers::mark_offered(&ctx); // from the extension
                    }
                    // (a quality picked in the browser's menu: its dialog opens with it)
                    let video = Some(turbodm::engine::video::VideoJob { choice: choice.unwrap_or_default(), ..Default::default() });
                    let req = AddRequest { url, referrer, cookies, user_agent, video, ..Default::default() };
                    add_dialog::handle_video(&ctx, req, silent);
                }
            }
        }
    });
}

/// Downloads finishing or failing: complete dialog, completion options, notifications; and the
/// scheduled queue done (Options → Scheduler: sleep or shut down then).
fn listen_events(ctx: &Rc<Ctx>, rx: async_channel::Receiver<Snapshot>) {
    let c = ctx.clone();
    glib::spawn_future_local(async move {
        while let Ok(snap) = rx.recv().await {
            finish::on_status(&c, snap);
        }
    });
    let (c, finished) = (ctx.clone(), ctx.manager.queue_finished());
    glib::spawn_future_local(async move {
        while let Ok(then) = finished.recv().await {
            power::countdown(&c, then, "The scheduled downloads have finished.");
        }
    });
}
