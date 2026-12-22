use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesRef, RegisterCtx, Widget, WidgetPod};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size};
use masonry::layout::{LenReq, Length};

use crate::ui::controls_width;
use crate::ui::scroll::HScroll;
use crate::ui::tokens::size;
use crate::ui::widgets::{BAR_HEIGHT, MaxContent, fixed_height, paint_frame};

pub struct ModeBar {
    buttons: WidgetPod<HScroll>,
}

impl ModeBar {
    pub fn new(buttons: NewWidget<HScroll>) -> NewWidget<Self> {
        NewWidget::new(ModeBar { buttons: buttons.to_pod() })
    }

    fn row(buttons: f64, width: f64) -> f64 {
        let (room, controls) = (width - size::SPACE_6 * 2.0, controls_width());
        if controls > 0.0 && buttons > room - controls { BAR_HEIGHT + size::BORDER_1 } else { 0.0 }
    }
}

impl Widget for ModeBar {
    type Action = masonry::core::NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.buttons);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, cross: Option<Length>) -> Length {
        let buttons = ctx.max_content(&mut self.buttons, Axis::Horizontal, None).get();
        let top = Self::row(buttons, cross.map_or(f64::INFINITY, Length::get));
        fixed_height(axis, len_req, top + BAR_HEIGHT, || buttons)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size_: Size) {
        let top = size_.height - BAR_HEIGHT;
        let controls = if top > 0.0 { 0.0 } else { controls_width() };
        let room = Size::new((size_.width - size::SPACE_6 * 2.0 - controls).max(0.0), BAR_HEIGHT - size::SPACE_4 * 2.0);
        ctx.run_layout(&mut self.buttons, room);
        ctx.place_child(&mut self.buttons, Point::new(size::SPACE_6, top + size::SPACE_4));
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let bounds = ctx.content_box();
        if bounds.height() > BAR_HEIGHT {
            paint_frame(painter, Rect::new(bounds.x0, BAR_HEIGHT, bounds.x1, BAR_HEIGHT + size::BORDER_1));
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.buttons.id()])
    }
}
