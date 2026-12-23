use masonry::app::RenderRoot;

use super::App;
use crate::ui::settings::{self, SettingsDialog, Tab};

impl App {
    pub(super) fn find_settings(&mut self, root: &mut RenderRoot, dialog: &mut SettingsDialog, query: &str) {
        if query.trim().is_empty() {
            dialog.index.clear();
        } else if dialog.index.is_empty() {
            let mut ctx = self.settings_context(dialog.section, None, 0);
            ctx.dictation = aquilum_core::speech::supported().then(|| self.dictation_state());
            dialog.index = settings::index(&self.workspace.core.settings.get_config(), ctx);
        }
        dialog.find(root, query);
    }

    pub(super) fn open_settings_tab(&mut self, root: &mut RenderRoot, dialog: &mut SettingsDialog, tab: &Tab) {
        self.select_section(root, dialog, tab.section);
        dialog.open(root, tab);
    }
}
