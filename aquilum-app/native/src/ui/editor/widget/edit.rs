use super::*;
use crate::ui::editor::change::{self, Change};
use crate::ui::editor::history::Step;

impl TextEditor {
    pub(super) fn replace(&mut self, range: Range<usize>, text: &str, kind: Kind) {
        let end = range.start + text.len();
        self.dispatch(vec![(range, text.to_owned())], Some((end, end)), kind);
    }

    pub(super) fn dispatch(&mut self, mut edits: Vec<(Range<usize>, String)>, selection: Option<(usize, usize)>, kind: Kind) {
        let Some(from) = edits.iter().map(|(range, _)| range.start).min() else { return };
        let until = edits.iter().map(|(range, _)| range.end).max().unwrap_or(from);
        let before = (self.anchor, self.focus);
        edits.sort_unstable_by_key(|(range, _)| std::cmp::Reverse(range.start));
        let mut changes: Vec<Change> = edits.into_iter().map(|(range, text)| self.splice(range, text)).collect();
        let mut selection = selection.unwrap_or_else(|| (change::map(before.0, &changes), change::map(before.1, &changes)));
        if self.doc.markdown.is_some() {
            for (range, number) in super::outline::renumbered(&self.doc, from..change::map(until, &changes)).into_iter().rev() {
                let change = self.splice(range, number);
                selection = (change.map(selection.0), change.map(selection.1));
                changes.push(change);
            }
        }
        self.place(selection, &changes);
        self.remember(changes, before, kind, true);
    }

    pub(super) fn remember(&mut self, changes: Vec<Change>, before: (usize, usize), kind: Kind, undoable: bool) {
        if let Some(relay) = &mut self.relay {
            let from = changes.iter().map(|change| change.at).min().unwrap_or(self.focus);
            relay.edit = Some(match relay.edit {
                Some((_, first, at)) => (kind, first, at.min(from)),
                None => (kind, before, from),
            });
        } else if undoable {
            self.history.record(Step { changes, before, after: (self.anchor, self.focus), kind, time: std::time::Instant::now() });
        } else if !changes.iter().all(|change| self.history.rebase(change, kind)) {
            self.history = Default::default();
        }
    }

    fn place(&mut self, selection: (usize, usize), changes: &[Change]) {
        (self.anchor, self.focus) = selection;
        self.affinity = Affinity::Downstream;
        self.column = None;
        self.refind(changes);
        self.reveal_edited_image();
    }

    fn splice(&mut self, range: Range<usize>, inserted: String) -> Change {
        self.doc.report(range.clone(), &inserted);
        self.apply_change(range, inserted)
    }

    pub(super) fn apply_change(&mut self, range: Range<usize>, inserted: String) -> Change {
        let removed = self.doc.copy(range.clone());
        self.doc.replace(range.clone(), &inserted);
        let change = Change { at: range.start, removed, inserted };
        let map = |at: usize| change.map(at);
        for (anchor, focus) in &mut self.extra_cursors {
            (*anchor, *focus) = (map(*anchor), map(*focus));
        }
        if let Some(session) = &mut self.table {
            session.start = map(session.start);
        }
        if let Some((place, _)) = &mut self.speech_preview {
            *place = change.map_range(place);
        }
        self.embed_scrolls = self.embed_scrolls.drain().map(|(start, x)| (map(start), x)).collect();
        self.table_hover = self.table_hover.map(|(start, hit)| (map(start), hit));
        self.hovered_link = self.hovered_link.map(|(start, hit)| (map(start), hit));
        self.unit = self.unit.take().map(|(count, range)| (count, change.map_range(&range)));
        if let Some(flash) = &mut self.flash {
            flash.range = change.map_range(&flash.range);
        }
        self.media.remap(map);
        change
    }

    fn reveal_edited_image(&mut self) {
        let p = self.doc.paragraph(self.doc.at_offset(self.focus));
        if matches!(p.block, crate::ui::editor::markdown::Block::Image) {
            self.doc.source = Some(p.start);
        }
    }

    pub(super) fn insert(&mut self, text: &str, kind: Kind) {
        let flat;
        let text = if self.single_line && text.contains(['\r', '\n']) {
            flat = text.replace("\r\n", " ").replace(['\r', '\n'], " ");
            flat.as_str()
        } else {
            text
        };
        self.replace(self.selection(), text, kind);
    }

    pub(super) fn delete(&mut self, forward: bool, word: bool) {
        let range = self.selection();
        if !range.is_empty() {
            self.replace(range, "", Kind::Other);
            return;
        }
        let range = self.doc.erase(self.focus, forward, word);
        if !range.is_empty() {
            self.replace(range, "", Kind::Deleting);
        }
    }

    pub(super) fn delete_to_line_start(&mut self) {
        let range = self.selection();
        if !range.is_empty() {
            self.replace(range, "", Kind::Other);
            return;
        }
        let (target, _) = self.line_edge(false);
        let start = if target < self.focus { target } else { self.doc.erase(self.focus, false, false).start };
        if start < self.focus {
            self.replace(start..self.focus, "", Kind::Other);
        }
    }

    pub(super) fn rewind(&mut self, redo: bool) -> bool {
        let Some(step) = self.history.take(redo) else { return false };
        let edits: Vec<(Range<usize>, String)> = if redo {
            step.changes.into_iter().map(|c| (c.at..c.at + c.removed.len(), c.inserted)).collect()
        } else {
            step.changes.into_iter().rev().map(|c| (c.at..c.at + c.inserted.len(), c.removed)).collect()
        };
        if step.kind == Kind::Outside {
            self.doc.outside = edits;
            return true;
        }
        let applied: Vec<Change> = edits.into_iter().map(|(range, text)| self.splice(range, text)).collect();
        self.place(if redo { step.after } else { step.before }, &applied);
        self.follow_cell();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cursor_follows_an_edit_made_at_another_one() {
        let mut editor = TextEditor::new("привет\nмир");
        editor.add_cursor_at(editor.doc.len());
        editor.replace(0..0, "\n", Kind::Other);
        assert_eq!(editor.extra_cursors, [(editor.doc.len(), editor.doc.len())]);
        editor.rewind(false);
        assert_eq!(editor.extra_cursors, [(editor.doc.len(), editor.doc.len())]);
    }

    #[test]
    fn a_rewritten_block_keeps_the_caret_on_its_text() {
        let mut editor = TextEditor::new("![](a.png|300)\nтекст");
        let end = editor.doc.len();
        (editor.anchor, editor.focus) = (end, end);
        editor.dispatch(vec![(0..14, "![](a.png|1200)".into())], None, Kind::Block);
        assert_eq!((editor.anchor, editor.focus), (end + 1, end + 1));
        editor.rewind(false);
        assert_eq!(editor.doc.whole(), "![](a.png|300)\nтекст");
    }

    #[test]
    fn a_caret_inside_a_rewritten_line_never_splits_a_letter() {
        let (old, new) = ("![48](Files/значок.svg)", "![300|left](Files/значок.svg)");
        for (old, new) in [(old, new), (new, old)] {
            for at in (0..=old.len()).filter(|&at| old.is_char_boundary(at)) {
                let mut editor = TextEditor::new(old);
                (editor.anchor, editor.focus) = (at, at);
                editor.dispatch(vec![(0..old.len(), new.into())], None, Kind::Block);
                assert!(new.is_char_boundary(editor.focus) && new.is_char_boundary(editor.anchor), "каретка {at} попала внутрь буквы: {}", editor.focus);
            }
        }
    }

    #[test]
    fn typing_at_several_cursors_is_one_undo_step() {
        let mut editor = TextEditor::new("ab\ncd\nef");
        editor.add_cursor_at(3);
        editor.add_cursor_at(6);
        editor.apply_multicursor_typing("X");
        assert_eq!(editor.doc.whole(), "Xab\nXcd\nXef");
        editor.rewind(false);
        assert_eq!(editor.doc.whole(), "ab\ncd\nef");
    }

    #[test]
    fn delete_to_line_start_removes_text_from_line_beginning_to_caret() {
        let mut editor = TextEditor::new("первая строка\nвторая строка");
        let at = "первая строка\nвторая ".len();
        (editor.anchor, editor.focus) = (at, at);
        editor.delete_to_line_start();
        assert_eq!(editor.doc.whole(), "первая строка\nстрока");
    }
}
