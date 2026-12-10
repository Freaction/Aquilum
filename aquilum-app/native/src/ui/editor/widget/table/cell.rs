use masonry::core::{ActionCtx, ErasedAction, LayoutCtx, RawCtx, TextEvent, WidgetId, WidgetPod};

use super::*;
use crate::ui::keymap::{self, Command as Key, Scope};

#[derive(Default)]
pub(in crate::ui::editor) struct Relay {
    pub(in crate::ui::editor) edit: Option<(Kind, (usize, usize), usize)>,
    pub(in crate::ui::editor) clip: Option<Rect>,
}

impl TextEditor {
    pub(in super::super) fn cell_pod() -> WidgetPod<TextEditor> {
        masonry::core::NewWidget::new(TextEditor { relay: Some(Relay::default()), ..TextEditor::new("") }).with_class(crate::ui::style::EDITOR_TEXT).to_pod()
    }

    fn cell_editor(&self, value: &str, align: masonry::parley::Alignment, focused: bool) -> TextEditor {
        let mut editor = TextEditor { styles: self.styles.clone(), style: self.style, smart: self.smart, relay: Some(Relay::default()), wake: self.wake.clone(), focused, ..TextEditor::new(value) }.markdown().with_resolver(self.doc.resolver.clone());
        (editor.doc.cell, editor.doc.align) = (true, align);
        editor
    }

    fn cell_frame(&self) -> Option<(Rect, Rect, String, masonry::parley::Alignment)> {
        let session = self.table.as_ref()?;
        let (r, c) = session.active?;
        let (range, view) = self.doc.table_at(session.start)?;
        let cell = view.cell(r, c)?;
        let origin = self.embed_origin(self.doc.at_offset(range.start));
        let at = view.cell_origin(cell, session.scroll_x) + origin;
        let inner = cell.rect.inset(-size::EDITOR_TABLE_CELL_PADDING);
        let rect = Rect::new(at.x - size::CARET_WIDTH, at.y, at.x + inner.width() + size::CARET_WIDTH, at.y + inner.height());
        Some((rect, view.viewport() + origin, view.model.value(r, c).to_owned(), view.model.alignment(c)))
    }

    pub(in super::super) fn fit_cell(&mut self, (editor, mut raw): (&mut TextEditor, RawCtx<'_>)) -> bool {
        let Some((rect, clip, value, align)) = self.cell_frame() else { return false };
        if let Some((anchor, focus)) = self.table.as_mut().and_then(|s| s.entry.take()) {
            *editor = self.cell_editor(&value, align, editor.focused);
            let len = editor.doc.len();
            (editor.anchor, editor.focus) = (editor.doc.floor(anchor.min(len)), editor.doc.floor(focus.min(len)));
            editor.follow_caret = true;
            raw.request_layout();
            raw.request_render();
        }
        if std::mem::take(&mut self.follow_caret) {
            editor.follow_caret = true;
            raw.request_layout();
        }
        let clip = Some(clip - rect.origin().to_vec2());
        if let Some(relay) = editor.relay.as_mut().filter(|relay| relay.clip != clip) {
            relay.clip = clip;
            raw.request_layout();
        }
        let (fcx, lcx) = raw.text_contexts();
        editor.ensure_layout(fcx, lcx, rect.width());
        let height = editor.doc.height();
        let Some(session) = self.table.as_mut().filter(|s| (s.height - height).abs() >= 0.5) else { return false };
        session.height = height;
        self.sync_editing();
        true
    }

    pub(in super::super) fn place_cell(&mut self, ctx: &mut LayoutCtx<'_>) {
        let Some(mut pod) = self.cell.take() else { return };
        if self.fit_cell(ctx.get_raw_mut(&mut pod)) {
            let (fcx, lcx) = ctx.text_contexts();
            self.ensure_layout(fcx, lcx, self.width);
        }
        let frame = self.cell_frame();
        ctx.set_stashed(&mut pod, frame.is_none());
        match frame {
            Some((rect, ..)) => {
                ctx.run_layout(&mut pod, rect.size());
                ctx.place_child(&mut pod, rect.origin());
                if ctx.is_focus_target() {
                    ctx.set_focus(pod.id());
                }
            }
            None if ctx.has_focus_target() && !ctx.is_focus_target() => ctx.request_focus(),
            None => {}
        }
        self.cell = Some(pod);
    }

    pub(in super::super) fn seat_cell(&mut self, ctx: &mut masonry::core::ComposeCtx<'_>) {
        let Some(mut pod) = self.cell.take() else { return };
        if let Some((rect, ..)) = self.cell_frame() {
            ctx.set_animated_child_scroll_translation(&mut pod, rect.origin() - rect.origin().round());
        }
        self.cell = Some(pod);
    }

    pub(in super::super) fn pan_cell(&mut self, target: Rect) -> bool {
        let Some((frame, clip, ..)) = self.cell_frame() else { return false };
        if target.x0 < frame.x0 - 1.0 || target.x1 > frame.x1 + 1.0 {
            return false;
        }
        let (x0, x1) = if frame.width() <= clip.width() { (frame.x0, frame.x1) } else { (target.x0, target.x1) };
        let shift = (x1 - clip.x1).max(0.0) + (x0 - clip.x0).min(0.0);
        let Some((session, view)) = self.table_parts() else { return false };
        let next = (session.scroll_x + shift).clamp(0.0, view.max_scroll());
        if next == session.scroll_x {
            return false;
        }
        session.scroll_x = next;
        self.remember_scroll()
    }

    pub(in super::super) fn cell_action(&mut self, ctx: &mut ActionCtx<'_>, action: &ErasedAction, source: WidgetId) {
        let Some(mut pod) = self.cell.take() else { return };
        if pod.id() == source
            && let Some(action) = action.downcast_ref::<TextAction>()
            && !matches!(action, TextAction::Menu(_))
        {
            ctx.set_handled();
            let (editor, _) = ctx.get_raw_mut(&mut pod);
            let selection = (editor.anchor, editor.focus);
            let edit = editor.relay.as_mut().and_then(|relay| relay.edit.take());
            match (action, edit) {
                (TextAction::Changed(value), Some((kind, before, from))) => {
                    self.write_cell(value, (before, from), selection, kind);
                    ctx.submit_action::<TextAction>(self.doc.changed());
                }
                (TextAction::Cancelled, _) => self.leave_table(),
                _ => {}
            }
            self.sync_editing();
            ctx.request_layout();
            ctx.request_render();
        }
        self.cell = Some(pod);
    }

    pub(in super::super) fn cell_key(&mut self, ctx: &mut EventCtx<'_>, event: &TextEvent) {
        let TextEvent::Keyboard(key) = event else { return };
        if key.state != KeyState::Down {
            return;
        }
        let command = keymap::command(&[Scope::Text, Scope::Table], &key.key, key.modifiers);
        let outcome = match command {
            Some(step @ (Key::Undo | Key::Redo)) => {
                if self.rewind(step == Key::Redo) {
                    self.changed(ctx);
                }
                ctx.set_handled();
                return;
            }
            Some(step @ (Key::NextCell | Key::PreviousCell)) => match self.table_parts() {
                Some((session, view)) => session.next(view, step == Key::PreviousCell),
                None => return,
            },
            Some(Key::CellBelow) => match self.table_parts() {
                Some((session, view)) => session.down(view),
                None => return,
            },
            _ => return,
        };
        self.apply(ctx, outcome);
        ctx.set_handled();
    }
}
