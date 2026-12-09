use masonry::accesskit::{Action, Node, Role};
use masonry::core::{
    render_text, AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update,
    UpdateCtx, Widget,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, RoundedRect, Size, Vec2};
use masonry::layout::{LenReq, Length};

use super::METRICS;
use crate::ui::icons::{self, Icon};
use crate::ui::tokens::size;
use crate::ui::widgets::{Press, Pressed};
use crate::ui::{text, theme};

const ICON: f64 = 14.0;
const ICON_STROKE: f64 = 2.0;
const ICON_GAP: f64 = size::SPACE_6;
const TAIL_GAP: f64 = size::SPACE_4;
const PADDING: f64 = 10.0;
const PADDING_ICON: f64 = size::SPACE_6;

pub struct Chip {
    label: String,
    icon: Option<Icon>,
    tail: Option<Icon>,
    press: Option<Press>,
    line: text::Line,
}

impl Chip {
    pub fn warning(icon: Icon, label: String) -> NewWidget<Self> {
        NewWidget::new(Chip { label, icon: Some(icon), tail: None, press: None, line: text::Line::default() })
    }

    pub fn link(label: String) -> NewWidget<Self> {
        NewWidget::new(Chip { label, icon: None, tail: Some(icons::ARROW_RIGHT), press: Some(Press::default()), line: text::Line::default() })
    }

    fn chrome(&self) -> f64 {
        let lead = if self.icon.is_some() { PADDING_ICON + ICON + ICON_GAP } else { PADDING };
        lead + PADDING + if self.tail.is_some() { TAIL_GAP + ICON } else { 0.0 }
    }
}

impl Widget for Chip {
    type Action = Pressed;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        if let Some(press) = &mut self.press
            && press.pointer(ctx, event)
        {
            ctx.submit_action::<Pressed>(Pressed);
        }
    }

    fn on_access_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &AccessEvent) {
        if self.press.is_some() && event.action == Action::Click {
            ctx.submit_action::<Pressed>(Pressed);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.line.refresh(ctx, event);
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        match axis {
            Axis::Horizontal => {
                let (fcx, lcx) = ctx.text_contexts();
                Length::px(self.line.width(fcx, lcx, &self.label, METRICS.chip()).ceil() + self.chrome())
            }
            Axis::Vertical => Length::px(size::DICTATION_CHIP_HEIGHT),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        let active = self.press.as_ref().is_some_and(|press| press.down) || (self.press.is_some() && ctx.is_hovered());
        let (fill, ink, icon_ink) = match (self.icon.is_some(), active) {
            (true, _) => (t.bg_danger_subtle, t.text_danger, t.icon_danger),
            (false, false) => (t.bg_accent_subtle, t.text_accent, t.text_accent),
            (false, true) => (t.border_accent_subtle, t.text_accent, t.text_accent),
        };
        painter.fill(RoundedRect::from_rect(bounds, bounds.height() / 2.0), fill).draw();
        let middle = bounds.center().y;
        let mut x = bounds.x0 + PADDING;
        if let Some(icon) = self.icon {
            icon.draw(painter, Point::new(bounds.x0 + PADDING_ICON, middle - ICON / 2.0), ICON, ICON_STROKE, icon_ink);
            x = bounds.x0 + PADDING_ICON + ICON + ICON_GAP;
        }
        let style = METRICS.chip();
        let room = (bounds.width() - self.chrome()).max(0.0);
        let layout = self.line.layout(ctx, &self.label, room, style);
        let width = f64::from(layout.width());
        render_text(painter, Affine::translate(Vec2::new(x, middle - style.line_height / 2.0)), layout, &[ink.into()], true);
        if let Some(tail) = self.tail {
            tail.draw(painter, Point::new(x + width + TAIL_GAP, middle - ICON / 2.0), ICON, ICON_STROKE, icon_ink);
        }
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        if self.press.is_some() { CursorIcon::Pointer } else { CursorIcon::Default }
    }

    fn accessibility_role(&self) -> Role {
        if self.press.is_some() { Role::Link } else { Role::Label }
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.label.clone());
        if self.press.is_some() {
            node.add_action(Action::Click);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
