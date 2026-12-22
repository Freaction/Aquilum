use masonry::core::{ActionCtx, ErasedAction, PropertySet, WidgetId, WidgetRef, find_widget_under_pointer};
use masonry::properties::{Gap, Padding};
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::Flex;

use super::grip::Grip;
use super::*;
use crate::i18n::t;
use crate::ui::editor::TextEditor;
use crate::ui::scroll::ScrollArea;
use crate::ui::widgets::{IconButton, Pressed};

#[derive(Debug)]
pub enum FieldAction {
    Committed,
    Stretched(f64),
}

pub struct InputBox<W: Widget> {
    child: WidgetPod<W>,
    width: Option<f64>,
    raised: bool,
    size: ControlSize,
    grip: Option<Grip>,
    secret: Option<(WidgetId, WidgetId, bool)>,
}

fn eye(masked: bool) -> (icons::Icon, String) {
    if masked { (icons::EYE, t("common.showPassword")) } else { (icons::EYE_OFF, t("common.hidePassword")) }
}

impl InputBox<Flex> {
    pub fn secret(mut field: NewWidget<TextEditor>, width: f64) -> NewWidget<Self> {
        field.widget.mask(true);
        let (icon, label) = eye(true);
        let button = NewWidget::new(IconButton::new(icon, label).inline());
        let secret = Some((field.id(), button.id(), true));
        let row = Flex::row().cross_axis_alignment(CrossAxisAlignment::Center).with(field, 1.0).with_fixed(button);
        let mut input = Self::new(NewWidget::new(row).with_props(PropertySet::new().with(Gap::new(Length::px(size::INPUT_GAP)))), width);
        input.widget.secret = secret;
        input
    }
}

impl InputBox<ScrollArea<TextEditor>> {
    pub fn area(field: NewWidget<TextEditor>, height: Option<f64>) -> NewWidget<Self> {
        let (x, y) = ControlSize::M.fit().field_padding();
        let field = field.with_props(PropertySet::new().with(Padding::from_vh(Length::px(y), Length::px(x))));
        let mut input = Self::new(NewWidget::new(ScrollArea::new(field).fill(true).cut(Grip::SIDE)), size::SETTINGS_MAX_WIDTH);
        input.widget.grip = Some(Grip::new(height));
        input
    }
}

impl<W: Widget> InputBox<W> {
    pub fn new(child: NewWidget<W>, width: f64) -> NewWidget<Self> {
        NewWidget::new(InputBox { child: child.to_pod(), width: Some(width), raised: false, size: ControlSize::M.fit(), grip: None, secret: None })
    }

    pub fn compact(child: NewWidget<W>) -> NewWidget<Self> {
        NewWidget::new(InputBox { child: child.to_pod(), width: None, raised: false, size: ControlSize::Xs.fit(), grip: None, secret: None })
    }

    pub fn raised(mut input: NewWidget<Self>) -> NewWidget<Self> {
        input.widget.raised = true;
        input
    }
}

impl<W: Widget> Widget for InputBox<W> {
    type Action = FieldAction;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        if let Some(grip) = &mut self.grip
            && grip.pointer(ctx, event)
        {
            ctx.submit_action::<FieldAction>(FieldAction::Stretched(grip.height()));
        }
    }

    fn on_action(&mut self, ctx: &mut ActionCtx<'_>, _props: &mut PropertiesMut<'_>, action: &ErasedAction, source: WidgetId) {
        let Some((field, button, masked)) = self.secret.as_mut().filter(|(_, button, _)| *button == source && action.downcast_ref::<Pressed>().is_some()) else { return };
        *masked = !*masked;
        let masked = *masked;
        ctx.set_focus(*field);
        ctx.mutate_later(*field, move |mut field| TextEditor::set_masked(&mut field.downcast(), masked));
        ctx.mutate_later(*button, move |mut button| {
            let (icon, label) = eye(masked);
            IconButton::set_icon(&mut button.downcast(), icon);
            IconButton::set_label(&mut button.downcast(), &label);
        });
        ctx.set_handled();
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::ChildFocusChanged(focused) = event {
            ctx.request_paint_only();
            if !focused {
                ctx.submit_action::<FieldAction>(FieldAction::Committed);
            }
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, cross: Option<Length>) -> Length {
        let (padding_x, padding_y) = self.size.field_padding();
        if let (Axis::Vertical, Some(grip)) = (axis, &self.grip) {
            return Length::px(grip.height());
        }
        match (axis, self.width, len_req) {
            (Axis::Horizontal, Some(width), _) => Length::px(width),
            (Axis::Horizontal, None, LenReq::FitContent(space)) => space,
            (Axis::Horizontal, None, _) => Length::px(padding_x * 2.0),
            (Axis::Vertical, ..) => {
                let inner = self.width.or(cross.map(Length::get)).unwrap_or(0.0) - padding_x * 2.0;
                let height = ctx.max_content(&mut self.child, Axis::Vertical, Some(Length::px(inner)));
                Length::px(height.get().max(self.size.field_content()) + padding_y * 2.0)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size_: Size) {
        if self.grip.is_some() {
            let inside = size_.to_rect().inset(-size::BORDER_1);
            ctx.run_layout(&mut self.child, inside.size());
            ctx.place_child(&mut self.child, inside.origin());
            return;
        }
        let (padding_x, padding_y) = self.size.field_padding();
        let inner = Size::new(size_.width - padding_x * 2.0, size_.height - padding_y * 2.0);
        let child = Size::new(inner.width, fit_height(ctx, &mut self.child, inner.width, inner.into()));
        ctx.run_layout(&mut self.child, child);
        let y = (size_.height - child.height) / 2.0;
        ctx.place_child(&mut self.child, Point::new(padding_x, y));
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let shape = RoundedRect::from_rect(ctx.content_box(), size::RADIUS_XL);
        if self.raised {
            box_shadow(painter, shape, t.input_raised_shadow);
        }
        painter.fill(shape, if self.raised { t.input_raised_bg } else { t.bg_surface }).draw();
        if ctx.has_focus_target() {
            let width = size::BORDER_4 - size::BORDER_1;
            let reach = size::BORDER_1 + width / 2.0;
            let outer = RoundedRect::from_rect(ctx.content_box().inflate(reach, reach), size::RADIUS_XL + reach);
            painter.stroke(&outer, &Stroke::new(width), t.border_focus_ring).draw();
            ring(painter, shape, t.border_focus);
        } else {
            ring(painter, shape, t.border_default);
        }
    }

    fn post_paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        if let Some(grip) = &self.grip {
            grip.paint(painter, ctx.content_box());
        }
    }

    fn find_widget_under_pointer<'c>(&'c self, ctx: QueryCtx<'c>, pos: Point) -> Option<WidgetRef<'c, dyn Widget>> {
        let held = self.grip.is_some() && Grip::holds(ctx.content_box(), ctx.to_local(pos));
        if held { Some(WidgetRef::new(self as &dyn Widget, ctx)) } else { find_widget_under_pointer(self, ctx, pos) }
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        if self.grip.is_some() { CursorIcon::NwseResize } else { CursorIcon::Default }
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}
