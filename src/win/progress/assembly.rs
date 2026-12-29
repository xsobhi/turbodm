//! Final assembly and the saved result, for a visible progress window.
use super::{Bar, ProgressWindow, Window, wnd};
use std::rc::Rc;
use turbodm::engine::{Snapshot, Status};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWL_STYLE, WS_VISIBLE};

/// Did TurboDM show this top-level window? IsWindowVisible also considers the
/// desktop itself, which can disappear while a remote session is disconnected.
fn shown(window: &Window) -> bool {
    // SAFETY: query our own top-level window. A closed window returns zero.
    unsafe { GetWindowLongPtrW(window.hwnd(), GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 }
}

pub(super) struct Assembly {
    window: Rc<Window>,
    heading: HWND,
    bar: Bar,
}

impl Drop for Assembly {
    fn drop(&mut self) {
        if shown(&self.window) { self.window.destroy(); }
    }
}

impl ProgressWindow {
    pub fn assembly(&self, s: &Snapshot) -> bool {
        let mut current = self.assembly.borrow_mut();
        if s.torrent.is_some() || !shown(&self.window) || (s.joining.is_none() && s.status != Status::Completed) {
            current.take();
            return false;
        }
        let a = current.get_or_insert_with(|| {
            let window = Window::dialog("Finishing download", Some(self.window.hwnd()), (440, 130), false);
            let heading = window.heading("");
            wnd::place(heading, 18, 14, 404, 28);
            wnd::place(window.label(&s.filename), 18, 48, 404, 22);
            let bar = Bar::new(&window);
            wnd::place(bar.hwnd, 18, 82, 404, 26);
            wnd::center(window.hwnd());
            window.show();
            Assembly { window, heading, bar }
        });
        if !shown(&a.window) { return false; }
        let (heading, detail, fraction) = turbodm::text::assembly(s);
        wnd::set_text(a.heading, &heading);
        a.bar.set(fraction, detail);
        true
    }
}
