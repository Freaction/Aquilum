use masonry::app::RenderRoot;

use super::super::App;
use crate::ui::widgets::{Collapse, Slot};

impl App {
    pub fn toggle_focus_mode(&mut self, root: &mut RenderRoot) {
        if self.compact() {
            return;
        }
        self.interface.set_focus_mode(!self.interface.focus_mode());
        self.apply_focus(root);
        if self.panel_visible() {
            self.request_panel(root);
        }
    }

    pub(in crate::app) fn apply_focus(&mut self, root: &mut RenderRoot) {
        let focus = self.interface.focus_mode();
        if let Some(chrome) = &self.chrome {
            chrome.rail.edit(root, |mut c| Collapse::set_open(&mut c, !focus, true));
            for shown in &chrome.focus_hidden {
                shown.edit(root, |mut v| Slot::set_shown(&mut v, !focus));
            }
            chrome.focus_shown.edit(root, |mut v| Slot::set_shown(&mut v, focus));
        }
        let compact = self.compact();
        for bar in self.bars() {
            bar.set_focus(root, focus, compact);
        }
        self.apply_panels(root, true);
    }
}
