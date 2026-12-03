use std::path::{Path, PathBuf};

use aquilum_core::search::paths::same_path;
use masonry::app::RenderRoot;
use serde::{Deserialize, Serialize};

use super::App;
use crate::file_ops;

#[derive(Deserialize, Serialize)]
struct Entry {
    note: PathBuf,
    previous: Option<PathBuf>,
}

pub(super) struct Quick {
    file: PathBuf,
    notes: Vec<Entry>,
    start: Option<(PathBuf, bool)>,
    keyboard: bool,
}

impl Quick {
    pub(super) fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("quick-notes.json");
        let notes = crate::state_file::load(&file).unwrap_or_default();
        Quick { file, notes, start: None, keyboard: false }
    }

    fn save(&self) {
        crate::state_file::save(&self.file, &self.notes, "быстрые заметки");
    }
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
        let unseen = self.quick.start.take().map(|(path, _)| path);
        let shown = self.tabs.active().path.clone();
        let previous = match shown.as_deref().and_then(|shown| self.quick.notes.iter().find(|entry| same_path(&entry.note, shown))) {
            Some(entry) if unseen.is_some() || blank(self.text.chars()) => entry.previous.clone(),
            _ => shown,
        };
        if let Some(unseen) = unseen {
            self.drop_quick(&unseen, true);
        }
        if self.new_note(root) && let Some(path) = self.tabs.active().path.clone() {
            self.quick.notes.push(Entry { note: path.clone(), previous });
            self.quick.save();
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

    pub(in crate::app) fn drop_quick(&mut self, left: &Path, blank: bool) {
        let quick = self.quick.notes.iter().any(|entry| same_path(&entry.note, left));
        let before = self.quick.notes.len();
        self.quick.notes.retain(|entry| !same_path(&entry.note, left) && entry.note.exists());
        if self.quick.notes.len() != before {
            self.quick.save();
        }
        if quick && blank && left.exists() {
            self.trash_quick(vec![left.to_path_buf()]);
        }
    }

    pub(super) fn sweep_quick(&mut self) {
        if self.quick.notes.is_empty() {
            return;
        }
        let empty: Vec<Entry> = std::mem::take(&mut self.quick.notes).into_iter().filter(|entry| std::fs::read_to_string(&entry.note).is_ok_and(|text| blank(text.chars()))).collect();
        self.quick.save();
        for entry in &empty {
            let Some(id) = self.tabs.find_path(&entry.note) else { continue };
            match entry.previous.clone().filter(|back| back.is_file() && self.tabs.find_path(back).is_none()) {
                Some(back) => self.tabs.replace(id, back),
                None => self.tabs.close(id),
            }
        }
        self.trash_quick(empty.into_iter().map(|entry| entry.note).collect());
    }

    fn trash_quick(&mut self, notes: Vec<PathBuf>) {
        let Some(workspace) = self.tree.root().map(Path::to_path_buf) else { return };
        let notes: Vec<PathBuf> = notes.into_iter().filter(|note| note.starts_with(&workspace)).collect();
        if notes.is_empty() {
            return;
        }
        crate::disk::wait();
        file_ops::trash_all(&self.workspace.core, None, workspace, notes);
    }
}

pub(super) fn blank(mut text: impl Iterator<Item = char>) -> bool {
    text.all(char::is_whitespace)
}
