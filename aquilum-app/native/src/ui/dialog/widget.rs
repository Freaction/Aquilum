use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, Layer, LayoutCtx, MeasureCtx, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, TextEvent, Update,
    UpdateCtx, Widget, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size};
use masonry::widgets::Flex;
use masonry::layout::{LenReq, Length};

use super::{CardSize, DialogAnswer, Modal};
use crate::ui::keymap::{self, Command, Scope};
use crate::ui::tokens::size;
use crate::ui::widgets::inside;

impl Widget for Modal {
    type Action = DialogAnswer;

    fn on_text_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &TextEvent) {
        if !self.closing {
            match keymap::pressed(&[Scope::Dialog], event) {
                Some(Command::Close) => ctx.submit_action::<DialogAnswer>(DialogAnswer::Cancel),
                Some(Command::Confirm) if self.enter_confirms => {
                    ctx.submit_action::<DialogAnswer>(DialogAnswer::Confirm);
                }
                _ => {}
            }
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn find_widget_under_pointer<'c>(&'c self, ctx: masonry::core::QueryCtx<'c>, pos: Point) -> Option<masonry::core::WidgetRef<'c, dyn Widget>> {
        if self.closing {
            return None;
        }
        masonry::core::find_widget_under_pointer(self, ctx, pos)
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::WidgetAdded) {
            self.id.set(ctx.widget_id().to_raw());
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        if self.intro.advance(interval) {
            ctx.request_anim_frame();
        } else if self.closing {
            ctx.submit_action::<DialogAnswer>(DialogAnswer::Closed);
        }
        ctx.request_paint_only();
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.card);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        ctx.context_size().length(axis).unwrap_or(Length::ZERO)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let area = inside(size, self.insets);
        let sized = |of: fn(Size) -> Size| of(area.size()).max(Size::ZERO);
        let fit = |ctx: &mut LayoutCtx<'_>, card: &mut WidgetPod<Flex>, frame: Size| {
            let height = ctx.compute_length(card, LenReq::MaxContent.into(), size.into(), Axis::Vertical, Some(Length::px(frame.width))).get();
            Size::new(frame.width, height.min(frame.height))
        };
        let (card, anchor) = match self.size {
            CardSize::Fit(max) => {
                let room = (area.size() - Size::new(size::SPACE_32, size::SPACE_32)).max(Size::ZERO);
                let card = fit(ctx, &mut self.card, Size::new(room.width.min(max), room.height));
                (card, card)
            }
            CardSize::Window(of) => {
                let card = sized(of);
                (card, card)
            }
            CardSize::Anchored(of) => {
                let frame = sized(of);
                (fit(ctx, &mut self.card, frame), frame)
            }
        };
        ctx.run_layout(&mut self.card, card);
        let origin = Self::centered(area, anchor).origin();
        let fullscreen = matches!(self.size, CardSize::Window(of) if of(size) == size);
        self.card_rect = if fullscreen { size.to_rect() } else { Rect::from_origin_size(origin, card) };
        if fullscreen && self.intro.running() {
            self.intro.finish();
        }
        ctx.place_child(&mut self.card, origin);
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let window = ctx.content_box();
        let shown = (self.intro.running() || self.closing).then(|| if self.closing { self.intro.reversed() } else { self.intro.value() });
        super::backdrop(painter, &self.id, window, self.card_rect, shown);
        super::frame(painter, window, self.card_rect);
    }

    fn accessibility_role(&self) -> Role {
        self.role
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.title.clone());
        node.set_modal();
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.card.id()])
    }

    fn as_layer(&mut self) -> Option<&mut dyn Layer> {
        Some(self)
    }
}

impl Layer for Modal {
    fn capture_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        if let PointerEvent::Down(e) = event
            && !self.closing
        {
            let position = ctx.local_position(e.state.position);
            if !self.card_rect.contains(position) {
                ctx.submit_action::<DialogAnswer>(DialogAnswer::Cancel);
            }
        }
    }
}
