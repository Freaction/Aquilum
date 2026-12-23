use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, PaintCtx, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, render_text};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, RoundedRect, Size};
use masonry::layout::{LenReq, Length};

use crate::ui::text::{Line, Style};
use crate::ui::theme;
use crate::ui::tokens::size;

const PADDING: f64 = size::SPACE_8;

pub struct Facts {
    pub text: String,
    pub(in crate::ui) line: Line,
}

impl Facts {
    pub const HEIGHT: f64 = size::SIZE_20;
    pub const INSET: f64 = size::SPACE_8;
    pub const GAP: &str = "   ";

    pub fn new() -> Self {
        Facts { text: String::new(), line: Line::tabular() }
    }

    pub fn set(this: &mut WidgetMut<'_, Self>, text: String) {
        this.widget.text = text;
        this.ctx.request_layout();
        this.ctx.request_render();
    }

    pub fn draw(&mut self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, at: Point) {
        if self.text.is_empty() {
            return;
        }
        let (t, style) = (theme::current(), Style::small());
        let layout = self.line.layout(ctx, &self.text, f64::MAX, style);
        let bounds = Rect::from_origin_size(at, (f64::from(layout.width()).ceil() + PADDING * 2.0, Self::HEIGHT));
        for fill in [t.editor_bg, t.bg_surface_overlay] {
            painter.fill(RoundedRect::from_rect(bounds, size::ROUNDED_SM), fill).draw();
        }
        let place = at + (PADDING, ((Self::HEIGHT - style.line_height) / 2.0).round());
        render_text(painter, Affine::translate(place.to_vec2()), layout, &[t.text_tertiary.into()], true);
    }
}

impl Widget for Facts {
    type Action = masonry::core::NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.line.refresh(ctx, event);
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        let (fonts, layouts) = ctx.text_contexts();
        Length::px(match axis {
            Axis::Horizontal => self.line.width(fonts, layouts, &self.text, Style::small()).ceil() + PADDING * 2.0,
            Axis::Vertical => Self::HEIGHT,
        })
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        self.draw(ctx, painter, Point::ORIGIN);
    }

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn accessibility_role(&self) -> Role {
        Role::Label
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_value(self.text.clone());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
