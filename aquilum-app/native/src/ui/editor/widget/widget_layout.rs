use masonry::core::{ComposeCtx, CursorIcon, LayoutCtx, MeasureCtx, PropertiesMut, PropertiesRef, QueryCtx, Update, UpdateCtx};
use masonry::kurbo::{Axis, Point, Size};
use masonry::layout::{LenReq, Length};
use masonry::parley::Affinity;
use super::TextEditor;
use crate::ui::editor::TextAction;

impl TextEditor {
    pub(super) fn do_update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.tip.update(ctx, event);
        match event {
            Update::FontsChanged => {
                if let Some(style) = self.style {
                    for property in style() {
                        self.styles.insert(property);
                    }
                }
                self.doc.fonts_changed();
                ctx.request_layout();
            }
            Update::RequestPanToChild(target) if self.pan_cell(*target) => {
                ctx.request_layout();
                ctx.request_render();
            }
            Update::HoveredChanged(false) => {
                if self.media_leave() | self.hovered_link.take().is_some() | self.block_bar.take_if(|(_, bar)| !bar.dragging()).is_some() | self.table_unhover() {
                    ctx.request_render();
                }
            }
            Update::FocusChanged(focused) => {
                self.focused = *focused;
                if *focused {
                    self.reset_blink();
                } else {
                    self.hide_suggest();
                    self.close_menu(|closed| ctx.submit_action::<TextAction>(closed));
                    if self.grips.off() {
                        ctx.request_compose();
                    }
                }
                ctx.request_layout();
                ctx.request_render();
                ctx.request_anim_frame();
            }
            _ => {}
        }
    }

    pub(super) fn do_measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, cross: Option<Length>) -> Length {
        match axis {
            Axis::Horizontal => match len_req {
                LenReq::MinContent => Length::ZERO,
                LenReq::MaxContent => Length::px(self.width),
                LenReq::FitContent(space) => space,
            },
            Axis::Vertical => {
                let width = cross.map_or(self.width, Length::get);
                let (fcx, lcx) = ctx.text_contexts();
                self.ensure_layout(fcx, lcx, width);
                if let Some(mut cell) = self.cell.take() {
                    if self.fit_cell(ctx.get_raw_mut(&mut cell)) {
                        let (fcx, lcx) = ctx.text_contexts();
                        self.ensure_layout(fcx, lcx, width);
                    }
                    self.cell = Some(cell);
                }
                Length::px(self.doc.height() + self.past_end)
            }
        }
    }

    pub(super) fn do_layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let (fcx, lcx) = ctx.text_contexts();
        self.ensure_layout(fcx, lcx, size.width);
        self.place_cell(ctx);
        if let Some(clip) = self.relay.as_ref().and_then(|relay| relay.clip) {
            ctx.set_clip_path(clip);
        }
        let shift = self.doc.take_shift();
        if shift != 0.0 {
            ctx.request_scroll_by(shift);
        }
        self.reveal_caret();
        if std::mem::take(&mut self.follow_caret) && self.laid_out() {
            let caret = self.caret();
            ctx.set_ime_area(caret);
            ctx.request_scroll_to(caret);
        }
        if std::mem::take(&mut self.follow_speech) && self.laid_out()
            && let Some((place, draft)) = &self.speech_preview
        {
            ctx.request_scroll_to(self.caret_at(place.start, draft.len(), Affinity::Downstream));
        }
        self.follow_code();
        if self.suggest.is_some() {
            self.publish_suggest(ctx.widget_id());
        }
        self.publish_commands(ctx.widget_id());
        if self.single_line {
            ctx.set_clip_path(size.to_rect());
        }
    }

    pub(super) fn do_compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        if let Some(settle) = self.follow_menu(ctx.window_transform(), |hidden| ctx.submit_action::<TextAction>(hidden)) {
            crate::ui::timer::wake(ctx.widget_id(), settle);
        }
        if let Some(at) = self.drag_at.filter(|_| ctx.is_active())
            && self.drag_select(ctx.window_transform().inverse() * at)
        {
            ctx.request_layout();
            ctx.request_paint_only();
        }
        self.place_grips(ctx);
        self.seat_cell(ctx);
        let (top, bottom) = super::visible(ctx.window_transform(), ctx.window_size());
        let view = ctx.window_transform().inverse().transform_rect_bbox(ctx.window_clip());
        if top.max(view.y0).max(0.0) < self.painted.0 || bottom.min(view.y1) > self.painted.1 {
            ctx.request_paint_only();
        }
        if std::mem::take(&mut self.doc.rebroke) {
            ctx.request_layout();
        }
        if self.single_line || self.doc.print {
            return;
        }
        if self.doc.track((top, bottom)) {
            ctx.request_layout();
        }
        if self.doc.growing() {
            crate::ui::timer::wake(ctx.widget_id(), std::time::Instant::now());
        }
        self.view = (view.y0, view.y1);
        self.doc.anchor_at(view.y0.max(0.0));
        let (keep, margin) = (self.doc.keep, bottom - top);
        let cover = margin / 4.0;
        if top - cover < keep.0 && keep.0 > 0.0 || bottom + cover > keep.1 {
            self.doc.keep = (top - margin, bottom + margin);
            ctx.request_layout();
        }
    }

    pub(super) fn do_get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        let point = ctx.to_local(pos);
        let pointer = ctx.pointer_type();
        self.media_cursor(point, crate::ui::keymap::pointer::reach(pointer))
            .or_else(|| self.table_cursor(point, !crate::ui::keymap::pointer::hovers(pointer)))
            .or_else(|| self.bar_cursor(point))
            .or_else(|| self.hand(point).then_some(CursorIcon::Pointer))
            .unwrap_or(CursorIcon::Text)
    }
}
