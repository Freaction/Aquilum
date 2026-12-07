use std::path::PathBuf;

use masonry::app::RenderRoot;

use super::App;

#[derive(Default)]
pub(super) struct Quick {
    start: Option<(PathBuf, bool)>,
    keyboard: bool,
}

impl App {
    #[cfg(any(target_os = "android", test))]
    pub fn quick_note(&mut self, root: &mut RenderRoot, dictate: bool) {
        if dictate && self.spoken.active() {
            if let Some(target) = self.spoken.target() {
                self.open(root, target);
            }
            return;
        }
        if dictate && !self.dictation.ready() {
            self.show_settings(root, crate::ui::settings::schema::Section::Dictation);
            return;
        }
        if self.new_note(root) && let Some(path) = self.tabs.active().path().map(ToOwned::to_owned) {
            self.quick.start = Some((path, dictate));
            self.start_quick(root);
        }
    }

    #[cfg(any(target_os = "android", test))]
    pub fn take_keyboard(&mut self) -> bool {
        std::mem::take(&mut self.quick.keyboard)
    }

    pub(in crate::app) fn start_quick(&mut self, root: &mut RenderRoot) {
        let Some(note) = &self.note else { return };
        let Some((_, dictate)) = self.quick.start.take_if(|(path, _)| note.is(path)) else { return };
        if dictate {
            self.toggle_dictation(root, "ярлык");
        } else if let Some(ids) = &self.note_ids {
            root.focus_on(Some(ids.body.id()));
            self.quick.keyboard = true;
        }
    }
}
