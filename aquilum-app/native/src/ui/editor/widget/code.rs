use super::*;
use crate::ui::editor::embed::panel;
use crate::ui::editor::sheet::Code;
use crate::ui::scroll::bar::Span;

pub(super) const COPIED: std::time::Duration = std::time::Duration::from_millis(1500);

impl TextEditor {
    pub(super) fn code_span(&self, code: &Code) -> Option<Span> {
        if code.body.is_empty() {
            return None;
        }
        let content = self.sheet().shown_lines(&code.body).filter_map(|j| self.doc.paragraph(j).laid()).map(|layout| f64::from(layout.width())).fold(0.0, f64::max);
        let track = Rect::new(code.area.x0, code.area.y1 - size::SCROLLBAR_WIDTH, code.area.x1, code.area.y1);
        let span = Span { track, viewport: track.width(), content, offset: self.doc.scroll_of(self.doc.paragraph(*code.body.start()).start), reach: 0.0 };
        (span.max() > 0.0).then(|| Span { offset: span.offset.min(span.max()), ..span })
    }

    pub(super) fn code_at(&self, point: Point) -> Option<Code> {
        let fonts = self.doc.markdown.as_ref()?;
        let code = self.sheet().code(self.index_at(point).filter(|&i| self.doc.block(i).is_code())?, fonts);
        (self.doc.paragraph(code.first).fold != Fold::Head && code.panel.contains(point)).then_some(code)
    }

    fn copy_at(&self, point: Point) -> Option<Code> {
        let header = panel::header(self.doc.markdown.as_ref()?.line);
        self.code_at(point).filter(|code| code.header && panel::button(code.panel, header).contains(point))
    }

    pub(super) fn scroll_code(&mut self, code: &Code, x: f64) {
        let (start, end) = (self.doc.paragraph(*code.body.start()).start, self.doc.paragraph(*code.body.end()).end());
        self.doc.scrolls.retain(|(from, _, _)| *from != start);
        if x > 0.0 {
            self.doc.scrolls.push((start, end, x));
        }
    }

    pub(super) fn copy_press(&mut self, ctx: &mut EventCtx<'_>, point: Point) -> bool {
        let Some(code) = self.copy_at(point) else { return false };
        let body: Vec<&str> = code.body.clone().map(|j| &self.doc.line(j)[self.doc.frame(j).lead..]).collect();
        ctx.set_clipboard(body.join("\n"));
        self.copied = Some((self.doc.paragraph(code.first).start, std::time::Instant::now()));
        ctx.request_anim_frame();
        ctx.set_handled();
        ctx.request_render();
        true
    }

    pub(super) fn copy_hover(&self, point: Point) -> Option<usize> {
        self.copy_at(point).map(|code| self.doc.paragraph(code.first).start)
    }

    pub(super) fn follow_code(&mut self) {
        let Some(fonts) = self.doc.markdown.as_ref() else { return };
        let i = self.doc.at_offset(self.focus);
        if !self.laid_out() || !self.doc.paragraph(i).decor().nowrap {
            return;
        }
        let code = self.sheet().code(i, fonts);
        let caret = self.caret().x0;
        let shift = if caret < code.area.x0 { caret - code.area.x0 } else { (caret + size::CARET_WIDTH - code.area.x1).max(0.0) };
        if shift != 0.0 {
            let offset = self.doc.scroll_of(self.doc.paragraph(i).start);
            self.scroll_code(&code, (offset + shift).max(0.0));
        }
    }
}
