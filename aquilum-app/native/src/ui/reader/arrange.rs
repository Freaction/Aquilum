use super::*;

impl ReaderView {
    pub(super) fn arrange(&mut self, ctx: &mut LayoutCtx<'_>, size: Size) {
        let room = size.to_rect();
        self.room = room;
        self.settle(ctx, Size::new(size.width, (size.height - Self::footer()).max(1.0)));
        self.body = Rect::from_origin_size((room.center().x - self.laid.width / 2.0, 0.0), self.laid);
        let dpi = ctx.scale_factor();
        let (fcx, lcx) = ctx.text_contexts();
        self.session.ensure(self.laid, &self.settings, dpi, fcx, lcx);
        self.pdf_bar.arrange(ctx, Rect { y1: self.body.y1, ..room });
        let selected = self.ordered().is_some() && !self.selecting;
        if let Some(button) = &mut self.quote_button {
            ctx.set_stashed(button, !selected);
            if selected {
                let width = TOOLBAR_WIDTH.min(room.width() - size::SPACE_24);
                let auto = SizeDef::new(LenDef::MaxContent, LenDef::MaxContent);
                let measured = ctx.compute_size(button, auto, LayoutSize::maybe(Axis::Horizontal, Some(Length::px(width))));
                ctx.run_layout(button, measured);
                let height = measured.height + size::SPACE_8 * 2.0;
                let left = room.x0 + ((room.width() - width) / 2.0).round();
                self.toolbar = Rect::new(left, self.body.y1 - size::SPACE_16 - height, left + width, self.body.y1 - size::SPACE_16);
                let button_x = self.toolbar.x1 - size::SPACE_12 - measured.width;
                ctx.place_child(button, Point::new(button_x, self.toolbar.y0 + size::SPACE_8));
                self.preview = Rect::new(self.toolbar.x0 + size::SPACE_12, self.toolbar.y0, button_x - size::GAP_MD, self.toolbar.y1);
            }
        }
        self.emit(ctx);
    }

    fn settle(&mut self, ctx: &mut LayoutCtx<'_>, area: Size) {
        if self.laid == Size::ZERO {
            self.laid = area;
        }
        if area != self.area && self.laid != area {
            self.resized = Some(std::time::Instant::now());
            crate::ui::timer::wake(ctx.widget_id(), std::time::Instant::now() + RESIZE_SETTLE);
        }
        self.area = area;
    }

    pub(super) fn resize_settled(&mut self, ctx: &mut UpdateCtx<'_>) {
        if self.resized.is_some_and(|at| at.elapsed() >= RESIZE_SETTLE) {
            self.resized = None;
            self.laid = self.area;
            self.report = true;
            ctx.request_layout();
        }
    }
}
