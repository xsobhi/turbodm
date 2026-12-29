//! A compact final step for a visible download. The engine can already start
//! the next download while the user sees the result of a very fast assembly.
use super::{ProgressWindow, frame};
use gtk::prelude::*;
use turbodm::engine::{Snapshot, Status};

pub(super) struct Assembly {
    window: gtk::Window,
    heading: gtk::Label,
    bar: gtk::ProgressBar,
}

impl Drop for Assembly {
    fn drop(&mut self) {
        self.window.close();
    }
}

impl ProgressWindow {
    pub fn assembly(&self, s: &Snapshot) -> bool {
        let mut current = self.assembly.borrow_mut();
        if s.torrent.is_some() || !self.window.is_visible() || (s.joining.is_none() && s.status != Status::Completed) {
            current.take();
            return false;
        }
        let a = current.get_or_insert_with(|| {
            let d = frame::dialog("Finishing download", Some(&self.window), 440);
            let heading = frame::heading("");
            d.body.set_spacing(10);
            d.body.append(&heading);
            d.body.append(&frame::label(&s.filename));
            let bar = gtk::ProgressBar::builder().show_text(true).build();
            d.body.append(&bar);
            d.window.present();
            Assembly { window: d.window, heading, bar }
        });
        let (heading, detail, fraction) = turbodm::text::assembly(s);
        a.heading.set_text(&heading);
        a.bar.set_fraction(fraction);
        a.bar.set_text(Some(&detail));
        a.window.is_visible()
    }
}
