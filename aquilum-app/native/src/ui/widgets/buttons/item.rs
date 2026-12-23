use masonry::accesskit::{Action, Node, Role};
use masonry::core::{
    AccessCtx, AccessEvent, CursorIcon, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update, UpdateCtx,
    Widget, WidgetMut, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, RoundedRect, Size};
use masonry::layout::{LenReq, Length};

use crate::ui::icons::Icon;
use crate::ui::tokens::size;
use crate::ui::widgets::{Press, Pressed, fixed_height};
use crate::ui::{text, theme};

pub struct ItemButton {
    icon: Option<Icon>,
    text: String,
    marks: Vec<(usize, usize)>,
    line: text::Line,
    press: Press,
    active: bool,
}

impl ItemButton {
    pub fn new(icon: impl Into<Option<Icon>>, text: impl Into<String>) -> Self {
        ItemButton { icon: icon.into(), text: text.into(), marks: Vec::new(), line: text::Line::default(), press: Press::default(), active: false }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn marks(mut self, marks: Vec<(usize, usize)>) -> Self {
        self.marks = marks;
        self
    }

    pub fn set_active(this: &mut WidgetMut<'_, Self>, active: bool) {
        if this.widget.active != active {
            this.widget.active = active;
            this.ctx.request_paint_only();
            this.ctx.request_accessibility_update();
        }
    }
}

impl Widget for ItemButton {
    type Action = Pressed;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        self.press.tap(ctx, event);
    }

    fn on_access_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &AccessEvent) {
        Press::access(ctx, event);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.line.refresh(ctx, event);
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, _cross: Option<Length>) -> Length {
        fixed_height(axis, len_req, size::SIZE_32, || size::SIZE_32)
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        let hovered = ctx.is_hovered() || self.press.down;
        paint_item_bg(painter, bounds, self.active, hovered);
        let hovered = hovered || self.active;
        let pad = size::SIDEBAR_ITEM_PADDING;
        let slot = size::SIDEBAR_ICON_SIZE;
        let glyph = size::SIZE_16;
        let inset = (slot - glyph) / 2.0;
        let icon_color = if hovered { t.sidebar_icon_hover } else { t.sidebar_icon };
        let mut text_x = pad;
        if let Some(icon) = self.icon {
            icon.draw(painter, Point::new(bounds.x0 + pad + inset, bounds.center().y - glyph / 2.0), glyph, 1.6, icon_color);
            text_x += slot + size::SIDEBAR_ITEM_GAP;
        }
        let available = (bounds.width() - text_x - pad).max(0.0);
        let layout = self.line.layout(ctx, &self.text, available, text::Style::ui(slot));
        let origin = Point::new(bounds.x0 + text_x, bounds.center().y - slot / 2.0);
        text::paint_marks(painter, layout, &self.marks, origin);
        render_text(painter, Affine::translate(origin.to_vec2()), layout, &[t.sidebar_text.into()], true);
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::Pointer
    }

    fn accessibility_role(&self) -> Role {
        Role::Button
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.text.clone());
        if self.active {
            node.set_selected(true);
        }
        node.add_action(Action::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

pub fn paint_item_bg(painter: &mut Painter<'_>, bounds: Rect, active: bool, hovered: bool) {
    let t = theme::current();
    let bg = if active { Some(t.sidebar_item_active_bg) } else { hovered.then_some(t.sidebar_item_hover_bg) };
    if let Some(bg) = bg {
        painter.fill(RoundedRect::from_rect(bounds, size::SIDEBAR_ITEM_RADIUS), bg).draw();
    }
}
