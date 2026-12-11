pub mod moves;
pub mod open;
pub mod reading;
pub mod steps;
pub mod strip;
pub mod titlebar;

use masonry::app::RenderRoot;

use super::{App, Outcome};

impl App {
    pub(in crate::app) fn new_tab(&mut self, root: &mut RenderRoot) -> Outcome {
        self.tabs.new_tab();
        self.show_active(root);
        Outcome { title: true, ..Outcome::default() }
    }

    pub(in crate::app) fn close_active_tab(&mut self, root: &mut RenderRoot) -> Outcome {
        self.tabs.close(self.tabs.active_id());
        self.show_active(root);
        Outcome { title: true, ..Outcome::default() }
    }
}
