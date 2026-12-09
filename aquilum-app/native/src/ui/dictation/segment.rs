use masonry::accesskit::{Action, Node, Role};
use masonry::core::{
    render_text, AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update,
    UpdateCtx, Widget,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Insets, Point, RoundedRect, Size, Stroke, Vec2};
use masonry::layout::{LenReq, Length};

use super::METRICS;
use crate::ui::icons::{self, Icon};
use crate::ui::tokens::size;
use crate::ui::widgets::{KEY_ICON_STROKE, Press, Pressed, Tip, key_icon};
use crate::ui::{text, theme};

const ICON_STROKE: f64 = 2.0;
const GAP: f64 = size::SPACE_8;
const KEY_GAP: f64 = size::SPACE_3;
const KEY_PADDING: f64 = 5.0;
const KEY_ICON: f64 = size::FONT_SIZE_12;
const KEY_ICON_PADDING: f64 = size::SPACE_3;
const KEY_RADIUS: f64 = size::RADIUS_MD;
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
    shown: bool,
    hint: String,
    keys: Vec<(String, Option<Icon>, text::Line)>,
    side: Side,
    line: text::Line,
    press: Press,
    tip: Tip,
}

impl Segment {
    pub fn start(label: String, keys: Vec<String>, hint: String, joined: bool) -> NewWidget<Self> {
        let keys = keys.into_iter().map(|key| { let icon = key_icon(&key); (key, icon, text::Line::default()) }).collect();
        let side = if joined { Side::Left } else { Side::Whole };
        NewWidget::new(Segment { icon: icons::MIC, label, shown: true, hint, keys, side, line: text::Line::default(), press: Press::default(), tip: Tip::new(true) })
    }

    pub fn menu(label: String) -> NewWidget<Self> {
        NewWidget::new(Segment { icon: icons::CHEVRON_DOWN, label, shown: false, hint: String::new(), keys: Vec::new(), side: Side::Right, line: text::Line::default(), press: Press::default(), tip: Tip::new(true) })
    }

    fn padding(&self) -> (f64, f64) {
        match self.side {
            Side::Left => (METRICS.padding, GAP),
            Side::Right => (GAP, GAP),
            Side::Whole => (METRICS.padding, METRICS.padding),
        }
    }

    fn icon_size(&self) -> f64 {
        if self.shown { METRICS.icon } else { MENU }
    }
}

impl Widget for Segment {
    type Action = Pressed;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        self.tip.pointer(ctx, event);
        if self.press.pointer(ctx, event) {
            ctx.submit_action::<Pressed>(Pressed);
        }
    }

    fn on_access_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &AccessEvent) {
        if event.action == Action::Click {
            ctx.submit_action::<Pressed>(Pressed);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.tip.update(ctx, event);
        self.line.refresh(ctx, event);
        for (_, _, line) in &mut self.keys {
            line.refresh(ctx, event);
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, _interval: u64) {
        self.tip.anim_frame(ctx, if self.hint.is_empty() { &self.label } else { &self.hint });
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        if axis == Axis::Vertical {
            return Length::px(METRICS.idle);
        }
        let (left, right) = self.padding();
        let mut width = left + self.icon_size() + right;
        let (fcx, lcx) = ctx.text_contexts();
        if self.shown {
            width += GAP + self.line.width(fcx, lcx, &self.label, METRICS.text()).ceil();
        }
        if !self.keys.is_empty() {
            width += GAP - KEY_GAP;
            for (key, icon, line) in &mut self.keys {
                width += KEY_GAP + match icon {
                    Some(_) => KEY_ICON + KEY_ICON_PADDING * 2.0,
                    None => line.width(fcx, lcx, key, METRICS.key()).ceil() + KEY_PADDING * 2.0,
                };
            }
        }
        Length::px(width)
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        if ctx.is_hovered() || self.press.down {
            let ring = size::BORDER_1;
            let (inset, radius) = match self.side {
                Side::Left => (Insets::new(-ring, -ring, 0.0, -ring), (METRICS.idle / 2.0 - ring, 0.0, 0.0, METRICS.idle / 2.0 - ring)),
                Side::Right => (Insets::new(0.0, -ring, -ring, -ring), (0.0, METRICS.idle / 2.0 - ring, METRICS.idle / 2.0 - ring, 0.0)),
                Side::Whole => (Insets::uniform(-ring), (METRICS.idle / 2.0 - ring, METRICS.idle / 2.0 - ring, METRICS.idle / 2.0 - ring, METRICS.idle / 2.0 - ring)),
            };
            let fill = if self.press.down { t.bg_surface_active } else { t.bg_surface_hover };
            painter.fill(RoundedRect::from_rect(bounds + inset, radius), fill).draw();
        }
        let middle = bounds.center().y;
        let icon = self.icon_size();
        let mut x = bounds.x0 + self.padding().0;
        self.icon.draw(painter, Point::new(x, middle - icon / 2.0), icon, ICON_STROKE, if self.shown { t.icon_secondary } else { t.icon_muted });
        x += icon;
        if self.shown {
            let style = METRICS.text();
            let layout = self.line.layout(ctx, &self.label, f64::INFINITY, style);
            render_text(painter, Affine::translate(Vec2::new(x + GAP, middle - style.line_height / 2.0)), layout, &[t.text_secondary.into()], true);
            x += GAP + f64::from(layout.width()).ceil();
        }
        let style = METRICS.key();
        x += GAP - KEY_GAP;
        for (key, icon, line) in &mut self.keys {
            let top = middle - style.line_height / 2.0 - size::BORDER_1;
            let left = x + KEY_GAP;
            let width = match icon {
                Some(icon) => {
                    icon.draw(painter, Point::new(left + KEY_ICON_PADDING, middle - KEY_ICON / 2.0), KEY_ICON, KEY_ICON_STROKE, t.text_tertiary);
                    KEY_ICON + KEY_ICON_PADDING * 2.0
                }
                None => {
                    let layout = line.layout(ctx, key, f64::INFINITY, style);
                    render_text(painter, Affine::translate(Vec2::new(left + KEY_PADDING, top + size::BORDER_1)), layout, &[t.text_tertiary.into()], true);
                    f64::from(layout.width()).ceil() + KEY_PADDING * 2.0
                }
            };
            let cap = RoundedRect::new(left, top, left + width, top + style.line_height + size::BORDER_1 * 2.0, KEY_RADIUS);
            painter.stroke(&RoundedRect::from_rect(cap.rect().inset(-size::BORDER_1 / 2.0), KEY_RADIUS - size::BORDER_1 / 2.0), &Stroke::new(size::BORDER_1), t.border_default).draw();
            x += KEY_GAP + width;
        }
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
