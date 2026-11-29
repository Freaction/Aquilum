use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, Layer, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget,
    WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, RoundedRect, Size, Vec2};
use masonry::layout::{LenDef, LenReq, Length, SizeDef};
use masonry::widgets::Flex;

use crate::ui::theme;
use crate::ui::tokens::size;
use crate::ui::widgets::{FAST, Intro, Label, Scale, beside, kbd};

pub struct TipLayer {
    label: WidgetPod<Label>,
    keys: Option<WidgetPod<Flex>>,
    trigger: Rect,
    axis: Axis,
    pub(super) bubble: Rect,
    intro: Intro,
}

impl TipLayer {
    pub fn new(text: &str, keys: Option<&str>, trigger: Rect, axis: Axis) -> NewWidget<Self> {
        let label = NewWidget::new(Label::new(text, |t| t.tooltip_text).scale(Scale::Small)).to_pod();
        let keys = keys.map(|keys| kbd(keys, size::SPACE_2, |t| t.tooltip_hint).to_pod());
        NewWidget::new(TipLayer { label, keys, trigger, axis, bubble: Rect::ZERO, intro: Intro::new(FAST) })
    }
}

impl Widget for TipLayer {
    type Action = masonry::core::NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::WidgetAdded) {
            ctx.set_opacity(self.intro.value() as f32);
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        if self.intro.advance(interval) {
            ctx.request_anim_frame();
        }
        ctx.set_opacity(self.intro.value() as f32);
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.label);
        if let Some(keys) = &mut self.keys {
            ctx.register_child(keys);
        }
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        ctx.context_size().length(axis).unwrap_or(Length::ZERO)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, window: Size) {
        let pad = Vec2::new(size::TOOLTIP_PADDING_X, size::TOOLTIP_PADDING_Y);
        let room = (size::TOOLTIP_MAX_WIDTH.min(window.width - size::SPACE_8 * 2.0) - pad.x * 2.0).max(0.0);
        let keys = self.keys.as_mut().map_or(Size::ZERO, |keys| {
            let wanted = ctx.compute_size(keys, SizeDef::MAX, window.into());
            ctx.run_layout(keys, wanted);
            wanted
        });
        let gap = if self.keys.is_some() { size::SPACE_8 } else { 0.0 };
        let line = ctx.compute_size(&mut self.label, SizeDef::MAX, window.into());
        let inline = line.width + gap + keys.width <= room;
        let text = if inline { line } else { ctx.compute_size(&mut self.label, SizeDef::new(LenDef::FitContent(Length::px(room)), LenDef::MaxContent), window.into()) };
        ctx.run_layout(&mut self.label, text);
        let (inner, at_text, at_keys) = if inline {
            let height = text.height.max(keys.height);
            (Size::new(text.width + gap + keys.width, height), Point::new(0.0, (height - text.height) / 2.0), Point::new(text.width + gap, (height - keys.height) / 2.0))
        } else {
            let below = if self.keys.is_some() { size::SPACE_4 + keys.height } else { 0.0 };
            (Size::new(text.width.max(keys.width), text.height + below), Point::ORIGIN, Point::new(0.0, text.height + size::SPACE_4))
        };
        let wanted = inner + (pad * 2.0).to_size();
        let (origin, _) = beside(self.trigger, wanted, window.to_rect(), self.axis, true);
        ctx.place_child(&mut self.label, origin + pad + at_text.to_vec2());
        if let Some(keys) = &mut self.keys {
            ctx.place_child(keys, origin + pad + at_keys.to_vec2());
        }
        self.bubble = Rect::from_origin_size(origin, wanted);
    }

    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        painter.fill(RoundedRect::from_rect(self.bubble, size::TOOLTIP_RADIUS), theme::current().tooltip_bg).draw();
    }

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn accessibility_role(&self) -> Role {
        Role::Tooltip
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = vec![self.label.id()];
        ids.extend(self.keys.as_ref().map(WidgetPod::id));
        ChildrenIds::from_slice(&ids)
    }

    fn as_layer(&mut self) -> Option<&mut dyn Layer> {
        Some(self)
    }
}

impl Layer for TipLayer {
    fn capture_pointer_event(&mut self, _ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, _event: &PointerEvent) {}
}
