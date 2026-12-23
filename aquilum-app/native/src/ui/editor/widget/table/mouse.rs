use masonry::core::{PointerButtonEvent, PointerEvent, PointerType, PointerUpdate};

use super::*;
use crate::ui::editor::markdown::Link;
use crate::ui::editor::widget::menu::Menu;
use crate::ui::editor::resolve::Request;
use crate::ui::editor::table::{Drag, Hit, Range2};
use crate::ui::keymap::gesture::GRIP;

impl TextEditor {
    pub(in super::super) fn table_context(&mut self, ctx: &mut EventCtx<'_>, point: Point) -> bool {
        let Some((start, hit)) = self.table_hit(point) else { return false };
        self.open_session(start);
        let Some((session, view)) = self.table_parts() else { return false };
        let last = (view.model.rows() - 1, view.model.cols() - 1);
        let (r, c, strip) = match hit {
            Hit::Cell(r, c, _) => (r, c, None),
            Hit::Row(r) => (r, 0, Some(Range2 { top: r, bottom: r, left: 0, right: last.1 })),
            Hit::Column(c) => (0, c, Some(Range2 { top: 0, bottom: last.0, left: c, right: c })),
            _ => return true,
        };
        let commands = session.context(view, r, c, strip);
        if let Some(resolver) = &self.doc.resolver {
            let at = ctx.window_transform() * point;
            resolver.request(Request::TableMenu { at, commands });
        }
        self.sync_editing();
        ctx.request_focus();
        ctx.request_layout();
        ctx.request_render();
        ctx.set_handled();
        true
    }

    pub(in super::super) fn table_press(&mut self, ctx: &mut EventCtx<'_>, point: Point, shift: bool, new_tab: bool, held: bool) -> bool {
        let Some((start, hit)) = self.table_hit(point) else {
            if self.table_active() {
                self.leave_table();
                self.sync_editing();
                ctx.request_layout();
            }
            return false;
        };
        self.media.selected = None;
        let (local, hovered) = (self.embed_local_at(start, point), self.table_hover.is_some_and(|(at, _)| at == start));
        self.open_session(start);
        if let Some(link) = self.doc.table_at(start).and_then(|(_, view)| self.cell_link(view, start, hit))
            && let Some(resolver) = &self.doc.resolver
        {
            resolver.request(Request::Open { target: link.target.clone(), wiki: link.wiki, new_tab });
            ctx.set_handled();
            return true;
        }
        let Some((session, view)) = self.table_parts() else { return false };
        if !matches!(hit, Hit::Bar | Hit::Thumb) {
            ctx.request_focus();
        }
        let hidden = matches!(hit, Hit::AddRow | Hit::AddCol) && session.active.is_none() && !hovered;
        let outcome = if hidden { Outcome::Leave } else { session.press(view, hit, local, shift) };
        if !matches!(outcome, Outcome::Cell) {
            ctx.capture_pointer();
        }
        if held {
            self.menu = Menu::Pressed(0);
        }
        self.apply(ctx, outcome);
        true
    }

    pub(in super::super) fn table_move(&mut self, ctx: &mut EventCtx<'_>, point: Point, pressed: bool, pointer: PointerType) -> bool {
        if !pressed {
            self.table_release(ctx);
        }
        if let Some(start) = self.table.as_ref().filter(|s| s.drag != Drag::None).map(|s| s.start) {
            let local = self.embed_local_at(start, point);
            if let Some((session, view)) = self.table_parts() {
                let outcome = session.moved(view, local, GRIP);
                if matches!(self.menu, Menu::Pressed(0)) && !matches!(outcome, Outcome::None) {
                    self.menu = Menu::Closed;
                }
                self.apply(ctx, outcome);
            }
            return true;
        }
        if self.hover_table(point, pointer) {
            ctx.request_render();
        }
        false
    }

    fn hover_table(&mut self, point: Point, pointer: PointerType) -> bool {
        let hover = self.table_hit(point).filter(|_| crate::ui::keymap::pointer::hovers(pointer));
        std::mem::replace(&mut self.table_hover, hover) != hover
    }

    pub(in super::super) fn cell_pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        match event {
            PointerEvent::Down(PointerButtonEvent { button, state, .. }) if crate::ui::keymap::pointer::press(*button) => {
                let point = ctx.local_position(state.position);
                if let Some(start) = self.table.as_ref().filter(|s| s.active.is_some()).map(|s| s.start) {
                    let at = self.embed_local_at(start, point);
                    if let Some(session) = &mut self.table
                        && let Some(from) = session.active
                    {
                        session.drag = Drag::Cells { from, at, moved: false };
                        self.menu = Menu::Pressed(state.count);
                    }
                }
            }
            PointerEvent::Move(PointerUpdate { current, pointer, .. }) if !current.buttons.is_empty() => {
                self.table_move(ctx, ctx.local_position(current.position), true, pointer.pointer_type);
            }
            PointerEvent::Up(up) => {
                let ranged = self.table.as_ref().is_some_and(|s| s.range.is_some());
                self.table_release(ctx);
                match ranged {
                    true => self.release_menu(ctx, Some((ctx.local_position(up.state.position), up.pointer.pointer_type))),
                    false => self.menu = Menu::Closed,
                }
            }
            PointerEvent::Cancel(_) => self.table_release(ctx),
            _ => {}
        }
    }

    pub(in super::super) fn table_unhover(&mut self) -> bool {
        self.table_hover.take().is_some()
    }

    pub(in super::super) fn table_release(&mut self, ctx: &mut EventCtx<'_>) {
        if self.table.as_ref().is_none_or(|s| s.drag == Drag::None) {
            return;
        }
        let Some((session, view)) = self.table_parts() else { return self.leave_table() };
        let outcome = session.release(view);
        self.apply(ctx, outcome);
    }

    pub(in super::super) fn table_scroll(&mut self, ctx: &mut EventCtx<'_>, point: Point, dx: f64, pointer: PointerType) -> bool {
        let Some((start, _)) = self.table_under(point) else { return false };
        if self.doc.table_at(start).is_none_or(|(_, view)| view.max_scroll() <= 0.0) {
            return false;
        }
        self.open_session(start);
        if let Some((session, view)) = self.table_parts() {
            session.scroll_x = (session.scroll_x + dx).clamp(0.0, view.max_scroll());
        }
        self.hover_table(point, pointer);
        if self.remember_scroll() {
            ctx.request_layout();
        }
        ctx.request_render();
        true
    }

    fn cell_link<'v>(&self, view: &'v TableView, start: usize, hit: Hit) -> Option<&'v Link> {
        let Hit::Cell(r, c, at) = hit else { return None };
        let cell = view.cell(r, c).filter(|_| self.doc.editing.is_none_or(|(at, cell, _)| (at, cell) != (start, (r, c))))?;
        cell.doc.link_at(at)
    }

    pub(in super::super) fn table_cursor(&self, point: Point, touch: bool) -> Option<CursorIcon> {
        let held = match self.table.as_ref().map_or(Drag::None, |s| s.drag) {
            Drag::None => None,
            Drag::Cells { .. } => Some(CursorIcon::Text),
            Drag::Strip { moved, .. } => Some(if moved { CursorIcon::Grabbing } else { CursorIcon::Move }),
            Drag::Resize { rows, .. } => Some(if rows { CursorIcon::RowResize } else { CursorIcon::ColResize }),
            Drag::Bar => Some(CursorIcon::Grab),
        };
        held.or_else(|| {
            let (start, hit) = self.table_hit(point)?;
            Some(match hit {
                Hit::Thumb => CursorIcon::Grab,
                Hit::Cell(..) if self.doc.table_at(start).is_some_and(|(_, view)| self.cell_link(view, start, hit).is_some()) => CursorIcon::Pointer,
                Hit::Cell(r, c, _) if touch && !self.table.as_ref().is_some_and(|s| s.start == start && s.active == self.doc.table_at(start).map(|(_, view)| view.model.anchor(r, c))) => {
                    CursorIcon::Cell
                }
                Hit::Cell(r, c, at) if self.doc.table_at(start).and_then(|(_, view)| view.cell(r, c)?.doc.media_at(at)).is_some_and(|(_, picture, local)| picture.frame.contains(local)) => CursorIcon::Default,
                Hit::Cell(..) => CursorIcon::Text,
                Hit::Column(_) | Hit::Row(_) | Hit::ColumnBorder(_) | Hit::RowBorder(_) if touch => CursorIcon::ContextMenu,
                Hit::Column(_) | Hit::Row(_) => CursorIcon::Move,
                Hit::ColumnBorder(_) => CursorIcon::ColResize,
                Hit::RowBorder(_) => CursorIcon::RowResize,
                Hit::AddRow | Hit::AddCol => CursorIcon::Pointer,
                Hit::Bar | Hit::Empty | Hit::Outside => CursorIcon::Default,
            })
        })
    }
}
