use masonry::accesskit::{Action, Node, Role};
use masonry::core::{
    AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update, UpdateCtx, Widget,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, BezPath, Circle, Point, Rect, RoundedRect, Size, Vec2};
use masonry::layout::{LenReq, Length};

use super::METRICS;
use crate::ui::icons;
use crate::ui::keymap::Command;
use crate::ui::tokens::size;
use crate::ui::widgets::{Press, Pressed, Tip};
use crate::ui::theme;

const BOX: f64 = 14.0;
const PLAY: &str = "M4 2.2v9.6c0 .6.65.95 1.15.62l7.2-4.8a.75.75 0 0 0 0-1.24l-7.2-4.8A.75.75 0 0 0 4 2.2z";
const CROSS_STROKE: f64 = 1.5 * 24.0 / BOX;

#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    Stop,
    Pause,
    Resume,
    Cancel,
}

pub struct RoundButton {
    glyph: Glyph,
    label: String,
    press: Press,
    tip: Tip,
}

impl RoundButton {
    pub fn new(glyph: Glyph, label: String) -> Self {
        RoundButton { glyph, label, press: Press::default(), tip: Tip::new(true) }
    }

    pub fn keys(mut self, command: Command) -> Self {
        self.tip.keys(command);
        self
    }
}

impl Widget for RoundButton {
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
        if matches!(event, Update::HoveredChanged(_)) {
            ctx.request_paint_only();
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, _interval: u64) {
        self.tip.anim_frame(ctx, &self.label);
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, _axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        Length::px(METRICS.button)
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        let center = bounds.center();
        let circle = Circle::new(center, bounds.width().min(bounds.height()) / 2.0);
        let active = ctx.is_hovered() || self.press.down;
        let fill = match (self.glyph, active) {
            (Glyph::Stop, _) => t.bg_danger,
            (Glyph::Resume, _) => t.bg_accent,
            (_, false) => t.button_secondary_bg,
            (_, true) => t.button_secondary_bg_hover,
        };
        painter.fill(circle, fill).draw();
        if active && matches!(self.glyph, Glyph::Stop | Glyph::Resume) {
            painter.fill(circle, if self.press.down { t.bg_surface_active } else { t.bg_surface_hover }).draw();
        }
        let scale = METRICS.button / size::DICTATION_BUTTON_SIZE;
        let origin = center - Vec2::new(BOX * scale / 2.0, BOX * scale / 2.0);
        let at = |x: f64, y: f64, w: f64, h: f64, r: f64| RoundedRect::from_rect(Rect::new(origin.x + x * scale, origin.y + y * scale, origin.x + (x + w) * scale, origin.y + (y + h) * scale), r * scale);
        match self.glyph {
            Glyph::Stop => painter.fill(at(2.0, 2.0, 10.0, 10.0, 2.5), t.text_on_accent).draw(),
            Glyph::Pause => {
                painter.fill(at(2.5, 1.5, 3.0, 11.0, 1.2), t.icon_secondary).draw();
                painter.fill(at(8.5, 1.5, 3.0, 11.0, 1.2), t.icon_secondary).draw();
            }
            Glyph::Resume => {
                if let Ok(path) = BezPath::from_svg(PLAY) {
                    painter.fill(Affine::translate(origin.to_vec2()) * Affine::scale(scale) * path, t.text_on_accent).draw();
                }
            }
            Glyph::Cancel => icons::X.draw(painter, origin, BOX * scale, CROSS_STROKE, t.icon_secondary),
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
        node.add_action(Action::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
