use super::*;
use crate::ui::scroll::Motion;

impl ReaderView {
    #[cfg(test)]
    pub fn pdf_rendered(&self) -> bool {
        self.session.pdf().is_some_and(|p| p.ready())
    }

    #[cfg(test)]
    pub fn pdf_released(&self) -> bool {
        self.session.pdf().is_some_and(|p| p.released())
    }

    pub fn is_pdf(&self) -> bool {
        self.session.pdf().is_some()
    }

    pub fn trim_pdf(this: &mut WidgetMut<'_, Self>) {
        if let Some(pdf) = this.widget.session.pdf_mut() {
            pdf.trim();
            this.ctx.forget_scene();
        }
    }

    pub fn poll_pdf(this: &mut WidgetMut<'_, Self>) -> Option<u32> {
        let pdf = this.widget.session.pdf_mut()?;
        let opening = pdf.total() == 0;
        if !pdf.poll() {
            return None;
        }
        if !opening {
            this.ctx.request_paint_only();
            return None;
        }
        let total = pdf.total();
        this.widget.total = total.max(1);
        this.widget.report = true;
        this.ctx.request_layout();
        Some(total)
    }

    pub fn pdf_control(this: &mut WidgetMut<'_, Self>, index: usize) {
        if this.widget.apply_pdf_control(index) {
            this.ctx.request_layout();
        }
    }

    fn apply_pdf_control(&mut self, index: usize) -> bool {
        let center = self.body.size().to_rect().center();
        let Some(pdf) = self.session.pdf_mut() else { return false };
        match index {
            0 => {
                pdf.turn(false);
            }
            1 => {
                pdf.turn(true);
            }
            2 => {
                pdf.zoom(1.0 / keymap::gesture::ZOOM_STEP, center);
            }
            3 => {
                pdf.zoom(keymap::gesture::ZOOM_STEP, center);
            }
            4 => pdf.fit(false),
            5 => pdf.fit(true),
            _ => return false,
        }
        self.report = true;
        true
    }

    pub fn pdf_zoom(this: &mut WidgetMut<'_, Self>, command: Command) -> bool {
        let handled = this.widget.zoom_pdf(command);
        if handled {
            this.ctx.request_layout();
        }
        handled
    }

    pub(super) fn zoom_pdf(&mut self, command: Command) -> bool {
        self.apply_pdf_control(match command {
            Command::ZoomIn => 3,
            Command::ZoomOut => 2,
            Command::ZoomReset => 4,
            _ => return false,
        })
    }

    pub(super) fn draw_pdf(&mut self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>) {
        let Some(pdf) = self.session.pdf_mut() else { return };
        pdf.request();
        let body = self.body;
        let offset = body.origin().to_vec2();
        self.pdf_viewport.publish(ctx.widget_id().to_raw(), ctx.window_transform().transform_rect_bbox(body), Axis::Vertical, pdf.scroll_offset());
        painter.with_fill_clip(body, |painter| {
            for (page, images) in pdf.pages() {
                let page = page + offset;
                painter.fill(page.size().to_rect(), masonry::peniko::Color::WHITE).transform(Affine::translate(page.origin().to_vec2())).draw();
                painter.with_fill_clip(page, |painter| {
                    for (image, transform) in images {
                        painter.draw_image(image, Affine::translate(offset) * transform);
                    }
                });
            }
        });
        if let Some(error) = &pdf.error {
            let message = format!("{}: {error}", t("reader.pdf.error"));
            let line = Self::line_height();
            let layout = self.preview_line.layout(ctx, &message, (body.width() - size::SPACE_32).max(1.0), Style::ui(line));
            render_text(painter, Affine::translate((body.x0 + size::SPACE_16, body.y0 + size::SPACE_16)), layout, &[theme::current().text_secondary.into()], true);
        }
        self.pdf_bar.paint(painter);
    }

    pub(super) fn pdf_pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let Content::Pdf(pdf) = &mut self.session else { return };
        let (body, bar) = (self.body, self.pdf_bar.rect);
        let changed = match self.pdf_drag.motion(ctx, event, body.height(), pdf.wide(), |p| body.contains(p) && !bar.contains(p)) {
            Some(Motion::Zoom(factor, at)) => pdf.zoom(factor, at - body.origin().to_vec2()),
            Some(Motion::Pan(delta)) => pdf.pan(delta),
            None => return,
        };
        self.moved(ctx, changed);
    }
}
