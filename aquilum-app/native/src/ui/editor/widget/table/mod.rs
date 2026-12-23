use super::*;
use crate::ui::editor::embed::View;
use crate::ui::editor::table::{Command, Outcome, Session, Table, TableView};

mod cell;
mod keys;
mod mouse;
mod write;

pub(super) use cell::Relay;

impl TextEditor {
    fn table_under(&self, point: Point) -> Option<(usize, Point)> {
        match self.head_embed_at(point)? {
            (p, View::Table(_), local) => Some((p.start, local)),
            _ => None,
        }
    }

    fn table_hit(&self, point: Point) -> Option<(usize, crate::ui::editor::table::Hit)> {
        let (start, local) = self.table_under(point)?;
        let (_, view) = self.doc.table_at(start)?;
        Some((start, view.hit(local, self.embed_scroll_x(start), crate::ui::keymap::gesture::GRIP)))
    }

    fn session(&self, start: usize) -> Session {
        Session { scroll_x: self.embed_scrolls.get(&start).copied().unwrap_or(0.0), ..Session::new(start) }
    }

    fn is_session(&self, start: usize) -> bool {
        self.table.as_ref().is_some_and(|s| s.start == start)
    }

    fn open_session(&mut self, start: usize) {
        if !self.is_session(start) {
            self.table = Some(self.session(start));
        }
    }

    pub(super) fn table_parts(&mut self) -> Option<(&mut Session, &TableView)> {
        let session = self.table.as_mut()?;
        let (_, view) = self.doc.table_at(session.start)?;
        Some((session, view))
    }

    pub(super) fn embed_scroll_x(&self, start: usize) -> f64 {
        match &self.table {
            Some(session) if session.start == start => session.scroll_x,
            _ => self.embed_scrolls.get(&start).copied().unwrap_or(0.0),
        }
    }

    fn remember_scroll(&mut self) -> bool {
        let Some(session) = &self.table else { return false };
        let before = self.embed_scrolls.insert(session.start, session.scroll_x);
        session.active.is_some() && before.unwrap_or(0.0) != session.scroll_x
    }

    pub(super) fn table_active(&self) -> bool {
        self.table.as_ref().is_some_and(|s| s.active.is_some() || s.range.is_some())
    }

    pub(super) fn sync_editing(&mut self) {
        self.doc.editing = self.table.as_ref().and_then(|s| s.active.map(|cell| (s.start, cell, s.height)));
    }

    fn apply(&mut self, ctx: &mut EventCtx<'_>, outcome: Outcome) {
        let scrolled = self.remember_scroll();
        let editing = self.doc.editing;
        self.follow_caret |= !matches!(outcome, Outcome::Cell) && self.entered();
        let relayout = match outcome {
            Outcome::None | Outcome::Copy(_) => return,
            Outcome::Cell => {
                self.cell.iter().for_each(|pod| ctx.forward_pointer(pod.id()));
                false
            }
            Outcome::Repaint => false,
            Outcome::Write(model) => {
                self.write_table(&model);
                ctx.submit_action::<TextAction>(self.doc.changed());
                true
            }
            Outcome::Leave => {
                self.leave_table();
                true
            }
            Outcome::Remove => {
                self.remove_table();
                ctx.submit_action::<TextAction>(self.doc.changed());
                true
            }
        };
        self.sync_editing();
        self.restart_blink(ctx);
        if relayout || scrolled || self.doc.editing != editing {
            ctx.request_layout();
        }
        ctx.request_render();
    }

    fn entered(&self) -> bool {
        self.table.as_ref().is_some_and(|session| session.entry.is_some())
    }

    fn remove_table(&mut self) {
        let Some(session) = self.table.take() else { return };
        let Some((range, _)) = self.doc.table_at(session.start) else { return };
        let end = (range.end + 1).min(self.doc.len());
        self.replace(range.start..end, "", Kind::Other);
        self.doc.editing = None;
    }

    pub fn table_command(this: &mut WidgetMut<'_, Self>, command: Command) {
        let widget = &mut *this.widget;
        let Some((session, view)) = widget.table_parts() else { return };
        match session.run(view, command) {
            Outcome::Write(model) => widget.write_table(&model),
            Outcome::Remove => widget.remove_table(),
            Outcome::Copy(text) => this.ctx.set_clipboard(text),
            _ => {}
        }
        widget.follow_caret |= widget.entered();
        widget.sync_editing();
        Self::edited(this);
    }

    pub fn insert_table(this: &mut WidgetMut<'_, Self>) {
        Self::insert_text(this, &Table::starter());
    }

    pub(super) fn leave_table(&mut self) {
        if let Some(after) = self.after_table() {
            (self.anchor, self.focus) = (after, after);
        }
        (self.table, self.doc.editing) = (None, None);
    }

    fn after_table(&self) -> Option<usize> {
        let (range, _) = self.doc.table_at(self.table.as_ref()?.start)?;
        Some((range.end + 1).min(self.doc.len()))
    }

    pub fn input_place(&self) -> Range<usize> {
        match self.after_table().filter(|_| self.table_active()) {
            Some(after) => after..after,
            None => self.selection(),
        }
    }

    pub(super) fn skip_tables(&mut self, forward: bool) {
        let Some((range, _)) = self.table_around(self.focus).filter(|_| self.laid_out()) else { return };
        let target = if forward { (range.end + 1).min(self.doc.len()) } else { range.start.saturating_sub(1) };
        self.focus = target;
        self.anchor = target;
    }
}
