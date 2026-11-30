use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, RoundedRect, Size};
use masonry::layout::{LenReq, Length};

use super::tip::Tip;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::tokens::size;

pub const SEGMENTS: u8 = 6;
const STROKE: f64 = 1.4;
const SEGMENT: f64 = 3.0;
const GAP: f64 = 1.5;
const HEIGHT: f64 = SEGMENTS as f64 * (SEGMENT + GAP) - GAP;

pub struct Meter {
    icon: Icon,
    lost: bool,
    lit: u8,
    label: String,
    tip: Tip,
}

impl Meter {
    /// `label` — что слушается (источник и устройства); всплывает при наведении.
    pub fn new(icon: Icon, lost: bool, label: String) -> NewWidget<Self> {
        NewWidget::new(Meter { icon, lost, lit: 0, label, tip: Tip::new(true) })
    }

    pub fn set_lit(this: &mut WidgetMut<'_, Self>, lit: u8) {
        if this.widget.lit != lit {
            this.widget.lit = lit;
            this.ctx.request_paint_only();
        }
    }
}

impl Widget for Meter {
    type Action = NoAction;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        self.tip.pointer(ctx, event);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.tip.update(ctx, event);
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, _interval: u64) {
        self.tip.anim_frame(ctx, &self.label);
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        let column = if self.lost { 0.0 } else { size::SPACE_4 + size::SIZE_4 };
        Length::px(if axis == Axis::Horizontal { size::SIZE_16 + column } else { HEIGHT.max(size::SIZE_16) })
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        let middle = bounds.center().y;
        let color = if self.lost { t.icon_danger } else { t.icon_secondary };
        self.icon.draw(painter, Point::new(bounds.x0, middle - size::SIZE_16 / 2.0), size::SIZE_16, STROKE * 24.0 / size::SIZE_16, color);
        if self.lost {
            return;
        }
        let left = bounds.x0 + size::SIZE_16 + size::SPACE_4;
        let bottom = middle + HEIGHT / 2.0;
        for segment in 0..SEGMENTS {
            let top = bottom - f64::from(segment + 1) * (SEGMENT + GAP) + GAP;
            let fill = match segment < self.lit {
                false => t.border_default,
                true if segment + 1 == SEGMENTS => t.icon_danger,
                true => t.bg_accent,
            };
            painter.fill(RoundedRect::new(left, top, left + size::SIZE_4, top + SEGMENT, SEGMENT / 2.0), fill).draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Meter
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.label.clone());
        node.set_numeric_value(f64::from(self.lit) / f64::from(SEGMENTS));
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
