use masonry::app::RenderRoot;

use super::super::App;
use crate::ui::file_tree::{Decor, ON};
use crate::file_ops;
use crate::ui::widgets::Slot;

impl App {
    pub(super) fn body_edited(&mut self, root: &mut RenderRoot, edits: &[crate::ui::editor::Edit]) {
        let could_affect_frontmatter = self.hidden == 0 && edits.iter().any(|edit| edit.head);
        let had = if could_affect_frontmatter { self.has_frontmatter() } else { self.hidden > 0 };
        if let Some(note) = &mut self.note {
            for edit in edits {
                note.touch(self.hidden + edit.range.start..self.hidden + edit.range.end, edit.inserted);
            }
        }
        self.adopt_body(root);
        self.queue_save();
        self.refresh_outline();
        self.refresh_stats(root);
        if could_affect_frontmatter {
            self.refresh_hero(root);
            self.metadata_changed(root, had);
        }
    }

    pub(in crate::app) fn adopt_body(&mut self, root: &mut RenderRoot) {
        let Some(mut text) = self.note_ids.as_ref().and_then(|ids| ids.body.get(root)).map(|body| body.inner().rope()) else { return };
        if self.hidden > 0 {
            text.insert(0, self.text.byte_slice(..crate::rope::floor(&self.text, self.hidden)).to_string());
        }
        self.text = text;
    }

    pub(in crate::app) fn commit_text(&mut self, root: &mut RenderRoot, text: crop::Rope) {
        let had = self.has_frontmatter();
        if let Some(note) = &mut self.note {
            let change = crate::rope::changed(&self.text, &text);
            note.touch(change.at..change.at + change.removed, change.inserted);
        }
        self.text = text;
        self.queue_save();
        self.metadata_changed(root, had);
        self.sync_body(root);
        self.refresh_hero(root);
    }

    pub(in crate::app) fn commit_note(&mut self) {
        if let Some(note) = &mut self.note {
            note.commit(&self.workspace.core, &self.text);
        }
        self.commit_away();
    }

    fn queue_save(&mut self) {
        if let Some(note) = &mut self.note {
            note.edit();
        }
    }

    fn metadata_changed(&mut self, root: &mut RenderRoot, had: bool) {
        let has = self.has_frontmatter();
        if has == had {
            return;
        }
        if has {
            self.expand_metadata(root, true);
        }
        let metadata = crate::ui::note::metadata_widget(self.metadata_state());
        if let Some(ids) = &self.note_ids {
            ids.metadata.edit(root, |mut slot| Slot::set_child(&mut slot, metadata));
        }
    }

    pub(super) fn toggle_metadata(&mut self, root: &mut RenderRoot) {
        let Some(expanded) = self.metadata_state() else { return };
        self.expand_metadata(root, !expanded);
        self.sync_body(root);
    }

    fn expand_metadata(&mut self, root: &mut RenderRoot, expanded: bool) {
        if let Some(note) = &self.note {
            self.tree.decorate(root, Decor::Properties, std::slice::from_ref(&note.path), expanded.then_some(ON));
        }
    }

    pub(super) fn title_taken(&self, root: &mut RenderRoot, input: &str) -> bool {
        let (Some(ids), Some(note)) = (&self.note_ids, &self.note) else { return false };
        ids.title.taken(root, &note.path, file_ops::title_target(&note.path, input))
    }

    pub(super) fn commit_title(&mut self, root: &mut RenderRoot, input: &str) {
        let Some(from) = self.note.as_ref().map(|n| n.path.clone()) else { return };
        match file_ops::title_target(&from, input).filter(|(to, _)| !file_ops::taken(&from, to)) {
            Some((to, _)) => self.rename_file(root, from, to),
            None => self.refresh_note_names(root),
        }
    }
}
