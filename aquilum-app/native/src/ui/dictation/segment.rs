use masonry::accesskit::{Action, Node, Role};
use masonry::core::{
    AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update,
    UpdateCtx, Widget,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Size};
use masonry::layout::{LenReq, Length};

use super::METRICS;
use crate::ui::icons::{self, Icon};
use crate::ui::tokens::size;
use crate::ui::theme;
use crate::ui::widgets::{Keycaps, PLAIN, Press, Pressed, Tip};

const ICON_STROKE: f64 = 2.0;
const GAP: f64 = size::SPACE_8;
const MENU: f64 = size::SIZE_16;

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
    Whole,
}

pub struct Segment {
    icon: Icon,
    label: String,
    hint: String,
    keys: Keycaps,
    side: Side,
    press: Press,
    tip: Tip,
    natural: f64,
}

impl Segment {
    pub fn start(label: String, keys: Keycaps, hint: String, joined: bool) -> NewWidget<Self> {
        let side = if joined { Side::Left } else { Side::Whole };
        NewWidget::new(Segment { icon: icons::MIC, label, hint, keys, side, press: Press::default(), tip: Tip::new(true), natural: 0.0 })
    }

    pub fn menu(label: String) -> NewWidget<Self> {
        NewWidget::new(Segment { icon: icons::CHEVRON_DOWN, label, hint: String::new(), keys: Keycaps::default(), side: Side::Right, press: Press::default(), tip: Tip::new(true), natural: 0.0 })
    }

    fn padding(&self) -> (f64, f64) {
        match self.side {
            Side::Left => (METRICS.padding, GAP),
            Side::Right => (GAP, GAP),
            Side::Whole => (METRICS.padding, METRICS.padding),
        }
    }

    fn icon_size(&self) -> f64 {
        if self.side == Side::Right { MENU } else { METRICS.icon }
    }
}

impl Widget for Segment {
    type Action = Pressed;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        self.tip.pointer(ctx, event);
        self.press.tap(ctx, event);
    }

    fn on_access_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &AccessEvent) {
        Press::access(ctx, event);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.tip.update(ctx, event);
        match event {
            Update::HoveredChanged(_) => ctx.request_paint_only(),
            Update::FontsChanged => {
                self.keys.clear();
                ctx.request_layout();
            }
            _ => {}
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, _interval: u64) {
        let text = if self.hint.is_empty() { self.label.clone() } else { format!("{} · {}", self.label, self.hint) };
        self.tip.anim_frame(ctx, &text);
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        if axis == Axis::Vertical {
            return Length::px(METRICS.idle);
        }
        let (left, right) = self.padding();
        let (fcx, lcx) = ctx.text_contexts();
        let keys = self.keys.width(fcx, lcx);
        self.natural = left + self.icon_size() + right + if keys > 0.0 { GAP + keys } else { 0.0 };
        Length::px(self.natural.max(METRICS.tap))
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        let middle = bounds.center().y;
        let icon = self.icon_size();
        let x = bounds.x0 + self.padding().0 + (bounds.width() - self.natural).max(0.0) / 2.0;
        let ink = if ctx.is_hovered() || self.press.down { t.icon_primary } else if self.side == Side::Right { t.icon_muted } else { t.icon_secondary };
        self.icon.draw(painter, Point::new(x, middle - icon / 2.0), icon, ICON_STROKE, ink);
        self.keys.paint(ctx, painter, x + icon + GAP, middle, PLAIN);
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::Pointer
    }

    fn accessibility_role(&self) -> Role {
        Role::Button
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.label.clone());
        if !self.hint.is_empty() {
            node.set_description(self.hint.clone());
        }
        node.add_action(Action::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
