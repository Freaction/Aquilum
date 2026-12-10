use super::*;
use crate::ui::editor::change::{self, Change};

fn framed(model: &Table, prefix: &str) -> String {
    format!("{prefix}{}", model.serialize().replace('\n', &format!("\n{prefix}")))
}

impl TextEditor {
    fn table_source(&self) -> Option<(Range<usize>, String)> {
        let (range, _) = self.doc.table_at(self.table.as_ref()?.start)?;
        let i = self.doc.at_offset(range.start);
        Some((range, self.doc.line(i)[..self.doc.frame(i).lead].to_owned()))
    }

    fn put_table(&mut self, range: Range<usize>, text: String, from: usize, selection: Option<(usize, usize)>, kind: Kind) {
        let change = change::narrowed(Change { at: range.start, removed: self.doc.slice(range.clone()).to_owned(), inserted: text }, from - range.start);
        if change.removed.is_empty() && change.inserted.is_empty() {
            if let Some(selection) = selection {
                (self.anchor, self.focus) = selection;
            }
            return;
        }
        self.dispatch(vec![(change.at..change.at + change.removed.len(), change.inserted)], selection, kind);
    }

    pub(in super::super) fn write_table(&mut self, model: &Table) {
        let Some((range, prefix)) = self.table_source() else { return };
        let from = range.end;
        self.put_table(range, framed(model, &prefix), from, None, Kind::Block);
    }

    pub(super) fn write_cell(&mut self, value: &str, (before, from): ((usize, usize), usize), after: (usize, usize), kind: Kind) {
        let Some(cell) = self.table.as_ref().and_then(|s| s.active) else { return };
        let Some((range, prefix)) = self.table_source() else { return };
        let Some((_, view)) = self.doc.table_at(range.start) else { return };
        let mut model = view.model.clone();
        model.set(cell.0, cell.1, value);
        let (source, text) = (self.doc.slice(range.clone()), framed(&model, &prefix));
        let from = self.in_source(&view.model, source, (from, from)).map_or(range.end, |(at, _)| at);
        let (before, after) = (self.in_source(&view.model, source, before), self.in_source(&model, &text, after));
        if let Some(before) = before {
            (self.anchor, self.focus) = before;
        }
        self.put_table(range, text, from, after, kind);
    }

    fn in_source(&self, table: &Table, source: &str, (anchor, focus): (usize, usize)) -> Option<(usize, usize)> {
        let cell = self.table.as_ref()?.active?;
        let (range, prefix) = self.table_source()?;
        let at = |local| table.source_offset(source, prefix.len(), cell, local).map(|at| range.start + at);
        Some((at(anchor)?, at(focus)?))
    }

    pub(in super::super) fn sync_cell(this: &mut WidgetMut<'_, Self>) {
        let Some(pod) = this.widget.cell.as_mut() else { return };
        let selection = {
            let child = this.ctx.get_mut(pod);
            (child.widget.anchor, child.widget.focus)
        };
        let widget = &*this.widget;
        let Some((range, _)) = widget.table_source() else { return };
        let Some((_, view)) = widget.doc.table_at(range.start) else { return };
        if let Some(mapped) = widget.in_source(&view.model, widget.doc.slice(range), selection) {
            (this.widget.anchor, this.widget.focus) = mapped;
        }
    }

    pub(super) fn table_around(&self, at: usize) -> Option<(Range<usize>, usize)> {
        let is_table = |k: usize| matches!(self.doc.paragraph(k).block, Block::Table { .. });
        let i = self.doc.at_offset(at);
        if self.doc.markdown.is_none() || !is_table(i) {
            return None;
        }
        let head = (0..=i).rev().find(|&k| matches!(self.doc.paragraph(k).block, Block::Table { first: true, .. }))?;
        let count = self.doc.line_count();
        let tail = (i..count).find(|&k| k + 1 >= count || !is_table(k + 1) || matches!(self.doc.paragraph(k).block, Block::Table { last: true, .. }))?;
        Some((self.doc.paragraph(head).start..self.doc.paragraph(tail).end(), self.doc.frame(head).lead))
    }

    pub(in super::super) fn follow_cell(&mut self) {
        let Some((range, lead)) = self.table_around(self.focus) else {
            (self.table, self.doc.editing) = (None, None);
            return;
        };
        let source = self.doc.slice(range.clone());
        let lines: Vec<&str> = source.split('\n').map(|line| line.get(lead..).unwrap_or("")).collect();
        let model = crate::ui::editor::table::parse_with(&lines, None);
        let place = |at: usize| model.as_ref()?.place(source, lead, at.clamp(range.start, range.end) - range.start);
        let found = place(self.focus).map(|(cell, focus)| (cell, (place(self.anchor).filter(|(other, _)| *other == cell).map_or(focus, |(_, anchor)| anchor), focus)));
        match found {
            Some((cell, selection)) => {
                self.open_session(range.start);
                if let Some(session) = &mut self.table {
                    session.enter(cell, selection);
                }
                self.sync_editing();
            }
            None => {
                let after = (range.end + 1).min(self.doc.len());
                (self.anchor, self.focus) = (after, after);
                (self.table, self.doc.editing) = (None, None);
            }
        }
    }
}
