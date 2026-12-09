use std::ops::Range;
use std::time::{Duration, Instant};

use masonry::app::RenderRoot;

use super::super::App;
use crate::ui::editor::TextEditor;
use crate::ui::scroll::ScrollArea;

pub const VIEW_SAVE_DELAY: Duration = Duration::from_millis(500);

impl App {
    pub(in crate::app) fn scroll_geometry(&self, root: &RenderRoot) -> Option<(f64, f64, f64)> {
        let ids = self.note_ids.as_ref()?;
        let scroll = root.get_widget(ids.scroll.id())?;
        let body = root.get_widget(ids.body.id())?;
        let top = |t: masonry::kurbo::Affine| (t * masonry::kurbo::Point::ZERO).y;
        let offset = scroll.downcast::<crate::ui::scroll::ScrollArea<masonry::widgets::Flex>>()?.inner().offset();
        Some((top(scroll.ctx().window_transform()), top(body.ctx().window_transform()), offset))
    }

    pub(in crate::app) fn capture_view(&mut self, root: &RenderRoot) {
        let Some((viewport, editor, _)) = self.scroll_geometry(root) else { return };
        let Some(ids) = &self.note_ids else { return };
        let Some(body) = ids.body.get(root) else { return };
        let Some((offset, px)) = body.inner().anchor_at(viewport - editor) else { return };
        self.view = Some((self.hidden + offset, px));
        self.view_due = Some(Instant::now() + VIEW_SAVE_DELAY);
    }

    pub fn restore_view(&mut self, root: &mut RenderRoot) -> bool {
        let Some((anchor, px)) = self.restore else { return false };
        let byte = anchor.saturating_sub(self.hidden);
        if !self.scroll_note_to(root, byte, |_| px, false) {
            return false;
        }
        root.run_rewrite_passes();
        self.scroll_note_to(root, byte, |_| px, false);
        self.restore = None;
        true
    }

    pub(in crate::app) fn flush_view(&mut self) {
        self.view_due = None;
        let units = self.view.map(|(anchor, px)| (self.units_of(anchor), px));
        let (Some(session), Some(note), Some((units, px))) = (self.session.as_mut(), self.note.as_ref(), units) else { return };
        if let Some(document) = session.document(&self.workspace.core, &note.path) {
            let _zone = aq_trace::zone("место в заметке: запись");
            session.save_view(&self.workspace.core, document, units as i64, px);
        }
    }

    pub(crate) fn reveal(&mut self, root: &mut RenderRoot, byte: usize, glide: bool) {
        self.scroll_note_to(root, byte, |height| -height / 2.0, glide);
    }

    pub(in crate::app) fn jump_to(&mut self, root: &mut RenderRoot, spot: Range<usize>, glide: bool) {
        self.reveal(root, spot.start, glide);
        let Some(ids) = &self.note_ids else { return };
        ids.body.edit(root, |mut body| {
            TextEditor::select_byte_range(&mut body, spot.start, spot.start);
            if !spot.is_empty() {
                TextEditor::flash(&mut body, spot);
            }
        });
    }

    fn scroll_note_to(&self, root: &mut RenderRoot, byte: usize, shift: impl FnOnce(f64) -> f64, glide: bool) -> bool {
        let Some((viewport, editor, offset)) = self.scroll_geometry(root) else { return false };
        let Some(ids) = &self.note_ids else { return false };
        let Some(top) = ids.body.get(root).and_then(|body| body.inner().top_of(byte)) else { return false };
        let height = root.get_widget(ids.scroll.id()).map_or(0.0, |w| w.ctx().bounding_box().height());
        let target = editor - viewport + offset + top + shift(height);
        ids.scroll.edit(root, |mut area| if glide { ScrollArea::glide_to(&mut area, target) } else { ScrollArea::set_offset(&mut area, target) });
        true
    }
}
