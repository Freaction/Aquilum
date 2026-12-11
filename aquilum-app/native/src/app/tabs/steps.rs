use std::path::{Path, PathBuf};

use masonry::app::RenderRoot;

use super::super::{App, Outcome};

pub(in crate::app) fn as_file(path: &Path) -> bool {
    super::super::book::is_book(path) || crate::images::file_kind(path).is_some()
}

impl App {
    pub(in crate::app) fn place(&mut self, path: PathBuf, new_tab: bool) {
        if as_file(&path) {
            self.read_file(path, new_tab);
        } else if new_tab {
            self.tabs.open_new(path);
        } else {
            self.tabs.open(path);
        }
    }

    pub fn navigate(&mut self, root: &mut RenderRoot, delta: isize) -> Outcome {
        let Some(path) = self.navigation.step(delta, self.tabs.active().file()) else { return Outcome::default() };
        self.place(path, false);
        self.show_active(root);
        Outcome { title: true, ..Outcome::default() }
    }
}
