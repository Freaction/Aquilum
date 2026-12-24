use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesRef, PropertySet, RegisterCtx, Widget, WidgetPod};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size};
use masonry::layout::{LayoutSize, LenReq, Length};
use masonry::peniko::Color;
use masonry::properties::Padding;

use crate::ui::theme;
use crate::ui::tokens::size;

pub fn frame_line() -> [Color; 2] {
    let t = theme::current();
    [t.sidebar_bg, t.sidebar_border]
}

pub fn paint_frame(painter: &mut Painter<'_>, line: Rect) {
    for color in frame_line() {
        painter.fill(line, color).draw();
    }
}

enum Ink {
    Plain(fn() -> Color),
    Frame,
}

pub struct Rule {
    axis: Axis,
    ink: Ink,
}

impl Rule {
    pub fn new(axis: Axis, color: fn() -> Color) -> NewWidget<Self> {
        NewWidget::new(Rule { axis, ink: Ink::Plain(color) })
    }

    pub fn frame(axis: Axis) -> NewWidget<Self> {
        NewWidget::new(Rule { axis, ink: Ink::Frame })
    }

    pub fn divider() -> NewWidget<Self> {
        Self::new(Axis::Horizontal, || theme::current().border_default)
    }

    pub fn separator() -> NewWidget<Self> {
        Self::new(Axis::Horizontal, || theme::current().menu_divider).with_props(PropertySet::new().with(Padding::vertical(Length::px(size::SPACE_4))))
    }
}

impl Widget for Rule {
    type Action = masonry::core::NoAction;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, _cross: Option<Length>) -> Length {
        match (axis == self.axis, len_req) {
            (true, LenReq::FitContent(space)) => space,
            (true, _) => Length::ZERO,
            (false, _) => Length::px(size::BORDER_1),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let line = ctx.content_box();
        match self.ink {
            Ink::Plain(color) => painter.fill(line, color()).draw(),
            Ink::Frame => {
                let [base, ink] = frame_line();
                let pixel = 1.0 / ctx.scale_factor();
                painter.fill(line.inflate(pixel, pixel), base).draw();
                painter.fill(line, ink).draw();
            }
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

pub struct Underlined {
    child: WidgetPod<dyn Widget>,
    base: fn() -> Color,
}

impl Underlined {
    pub fn new(child: NewWidget<impl Widget + ?Sized>, base: fn() -> Color) -> NewWidget<Self> {
        NewWidget::new(Underlined { child: child.erased().to_pod(), base })
    }
}

impl Widget for Underlined {
    type Action = masonry::core::NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, cross: Option<Length>) -> Length {
        let context = LayoutSize::maybe(axis.cross(), cross);
        let inner = ctx.compute_length(&mut self.child, len_req.into(), context, axis, cross);
        if axis == Axis::Vertical { Length::px(inner.get() + size::BORDER_1) } else { inner }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let inner = Size::new(size.width, (size.height - size::BORDER_1).max(0.0));
        ctx.run_layout(&mut self.child, inner);
        ctx.place_child(&mut self.child, Point::ZERO);
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let bounds = ctx.content_box();
        painter.fill(bounds, (self.base)()).draw();
        paint_frame(painter, Rect::new(bounds.x0, bounds.y1 - size::BORDER_1, bounds.x1, bounds.y1));
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}
