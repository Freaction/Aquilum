use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, ComposeCtx, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx,
    RegisterCtx, Update, UpdateCtx, Widget, WidgetRef, find_widget_under_pointer,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Size};
use masonry::layout::{LayoutSize, LenReq, Length};

use super::Scrolled;
use super::bar::Scrollbar;
use super::area::ScrollArea;
use crate::ui::keymap::gesture::{EDGE_SCROLL_RATE, EDGE_SCROLL_REACH};
use crate::ui::tokens::size;

impl<W: Widget> ScrollArea<W> {
    fn measure_cross(&mut self, ctx: &mut MeasureCtx<'_>, cross: Option<Length>) -> Length {
        let content = ctx.compute_length(&mut self.child, LenReq::MaxContent.into(), LayoutSize::NONE, Axis::Horizontal, None);
        let height = ctx.compute_length(&mut self.child, LenReq::MaxContent.into(), LayoutSize::NONE, Axis::Vertical, Some(content));
        let overflow = cross.is_some_and(|width| content.get() > width.get() + 0.5);
        Length::px(height.get() + if overflow { size::SCROLLBAR_WIDTH } else { 0.0 })
    }
}

impl<W: Widget> Widget for ScrollArea<W> {
    type Action = Scrolled;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        let before = self.offset;
        self.pointer(ctx, event);
        if self.offset != before {
            ctx.submit_action::<Scrolled>(Scrolled(self.offset));
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        let seconds = (interval as f64 / 1e9).min(0.05);
        let before = self.offset;
        if self.edge != 0.0 {
            let reach = self.edge.clamp(-EDGE_SCROLL_REACH, EDGE_SCROLL_REACH);
            self.jump(self.offset + reach * EDGE_SCROLL_RATE * seconds);
            if self.offset != before {
                ctx.request_anim_frame();
            }
        } else {
            let Some(mut glide) = self.glide else { return };
            let running = glide.advance(seconds);
            self.offset = glide.position().clamp(0.0, self.max_offset());
            self.glide = running.then_some(glide);
            if running {
                ctx.request_anim_frame();
            }
        }
        if self.offset != before {
            ctx.request_compose();
            ctx.request_post_paint();
            ctx.submit_action::<Scrolled>(Scrolled(self.offset));
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        let before = self.offset;
        if let Update::ScrollBy(dy) = event
            && self.axis == Axis::Vertical
        {
            self.offset += dy;
            if let Some(glide) = &mut self.glide {
                glide.shift(*dy);
            }
            self.clamp();
            ctx.request_compose();
            ctx.request_post_paint();
        }
        if let Update::RequestPanToChild(target) = event {
            self.glide = None;
            let (start, end) = match self.axis {
                Axis::Vertical => (target.y0, target.y1),
                Axis::Horizontal => (target.x0, target.x1),
            };
            let room = ((self.view() - (end - start)) / 2.0).clamp(0.0, size::SPACE_24);
            let (start, end) = (start - room, end + room);
            if start < self.offset {
                self.offset = start;
            } else if end > self.offset + self.view() {
                self.offset = end - self.view();
            }
            self.clamp();
            ctx.request_compose();
            ctx.request_post_paint();
        }
        if self.announce && self.offset != before {
            ctx.submit_action::<Scrolled>(Scrolled(self.offset));
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, cross: Option<Length>) -> Length {
        if self.axis == Axis::Horizontal && axis == Axis::Vertical {
            return self.measure_cross(ctx, cross);
        }
        match len_req {
            LenReq::MinContent => Length::ZERO,
            LenReq::FitContent(space) => space,
            LenReq::MaxContent => {
                let context = LayoutSize::maybe(axis.cross(), cross);
                ctx.compute_length(&mut self.child, len_req.into(), context, axis, cross.filter(|_| axis == Axis::Vertical))
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.viewport = size;
        let axis = self.axis;
        let room = size.get_coord(axis.cross()) >= size::SCROLLBAR_WIDTH;
        let view = self.view();
        let overflows = |child: Size| room && child.get_coord(axis) > view + 0.5;
        let bar = |overflow: bool| if overflow { size::SCROLLBAR_WIDTH } else { 0.0 };
        let assumed = self.overflow && room;
        let mut child = self.layout_child(ctx, size, bar(assumed));
        self.overflow = overflows(child);
        if self.overflow != assumed {
            child = self.layout_child(ctx, size, bar(self.overflow));
            self.overflow = overflows(child) || self.overflow && !assumed;
        }
        ctx.run_layout(&mut self.child, child);
        self.content = child.get_coord(axis);
        // Смещение обрезается в compose, после сдвигов, которые содержимое запросило в своей раскладке (ScrollBy):
        // обрезанное здесь по сжавшемуся содержимому, оно потеряло бы точку, от которой считан сдвиг.
        let clamped = self.offset.clamp(0.0, self.max_offset());
        if self.announce && clamped != self.offset {
            ctx.submit_action::<Scrolled>(Scrolled(clamped));
        }
        ctx.set_clip_path(size.to_rect());
        ctx.place_child(&mut self.child, Point::ZERO);
    }

    fn compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        self.clamp();
        let scale = ctx.scale_factor();
        let offset = (self.offset * scale).round() / scale;
        let shift = self.shift(offset);
        ctx.set_animated_child_scroll_translation(&mut self.child, shift);
        if self.axis == Axis::Vertical {
            aq_trace::counter("прокрутка: смещение", self.offset);
            let id = ctx.widget_id().to_raw();
            crate::render::scroll::publish(id, ctx.window_transform().transform_rect_bbox(self.viewport.to_rect()), offset);
            self.published = Some(id);
        }
    }

    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, _painter: &mut Painter<'_>) {}

    fn post_paint(&mut self, _ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        if !self.overflow {
            return;
        }
        crate::render::sprite::paint(&self.thumb, self.bar.color());
        painter.fill(self.bar.shape(&self.span()), &self.thumb).draw();
    }

    fn find_widget_under_pointer<'c>(&'c self, ctx: QueryCtx<'c>, pos: Point) -> Option<WidgetRef<'c, dyn Widget>> {
        let over_bar = self.overflow && ctx.bounding_box().contains(pos) && Scrollbar::edge(self.axis, self.viewport).contains(ctx.to_local(pos));
        if over_bar { Some(WidgetRef::new(self as &dyn Widget, ctx)) } else { find_widget_under_pointer(self, ctx, pos) }
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        if self.overflow { self.bar.cursor(ctx.to_local(pos), &self.span()) } else { CursorIcon::Default }
    }

    fn accessibility_role(&self) -> Role {
        Role::ScrollView
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_clips_children();
        match self.axis {
            Axis::Vertical => {
                node.set_scroll_y(self.offset);
                node.set_scroll_y_min(0.0);
                node.set_scroll_y_max(self.max_offset());
            }
            Axis::Horizontal => {
                node.set_scroll_x(self.offset);
                node.set_scroll_x_min(0.0);
                node.set_scroll_x_max(self.max_offset());
            }
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}
