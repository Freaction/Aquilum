use masonry::accesskit::{Action, Node, Role};
use masonry::core::{
    AccessCtx, AccessEvent, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx,
    Widget, WidgetMut, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Circle, Point, Rect, RoundedRect, Size, Stroke};
use masonry::parley::{Affinity, Cursor};
use masonry::layout::{LenReq, Length};
use masonry::peniko::Color;
use std::ops::Range;

use super::MenuChoice;
use crate::ui::tokens::size;
use crate::ui::widgets::{Press, fixed_height};
use crate::ui::{icons, text, theme};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Plain,
    Watched,
    Parent,
    Sub,
}

pub(super) struct MenuItem {
    index: usize,
    parent: usize,
    label: String,
    icon: Option<icons::Icon>,
    disabled: bool,
    checked: bool,
    checkable: bool,
    kind: Kind,
    swatch: Option<Option<Color>>,
    line: text::Line,
    press: Press,
    touch: bool,
    pub(super) current: bool,
    pub(super) found: Option<Range<usize>>,
    reveal: bool,
}

impl MenuItem {
    pub(super) fn new(index: usize, label: &str, icon: Option<icons::Icon>, disabled: bool, checked: bool, checkable: bool, kind: Kind) -> Self {
        MenuItem {
            index,
            parent: 0,
            label: label.to_owned(),
            icon,
            disabled,
            checked,
            checkable,
            kind,
            swatch: None,
            line: text::Line::default(),
            press: Press::default(),
            touch: false,
            current: false,
            found: None,
            reveal: false,
        }
    }

    pub(super) fn set_current(this: &mut WidgetMut<'_, Self>, current: bool) {
        if this.widget.current != current {
            this.widget.current = current;
            this.widget.reveal = current;
            this.ctx.request_layout();
        }
    }

    pub(super) fn swatch(parent: usize, index: usize, swatch: &super::Swatch<'_>, checked: bool) -> Self {
        MenuItem { parent, swatch: Some(swatch.color), ..Self::new(index, swatch.label, None, false, checked, true, Kind::Sub) }
    }

    fn choice(&self) -> Option<MenuChoice> {
        match self.kind {
            Kind::Parent => Some(MenuChoice::Hover(self.index)),
            Kind::Sub => Some(MenuChoice::Sub(self.parent, self.index)),
            Kind::Plain | Kind::Watched => Some(MenuChoice::Item(self.index)),
        }
    }

    fn leads(&self) -> bool {
        self.icon.is_some() || self.swatch.is_some()
    }

    pub(super) fn height() -> f64 {
        size::PADDING_2XS * 2.0 + size::SIZE_20
    }
}

impl Widget for MenuItem {
    type Action = MenuChoice;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        if let PointerEvent::Move(update) = event {
            self.touch = !crate::ui::keymap::pointer::hovers(update.pointer.pointer_type);
        }
        if self.press.pointer(ctx, event) && !self.disabled
            && let Some(choice) = self.choice()
        {
            ctx.submit_action::<MenuChoice>(choice);
        }
    }

    fn on_access_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &AccessEvent) {
        if event.action == Action::Click && !self.disabled
            && let Some(choice) = self.choice()
        {
            ctx.submit_action::<MenuChoice>(choice);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::HoveredChanged(hovered) => {
                ctx.request_paint_only();
                if *hovered && !self.touch && matches!(self.kind, Kind::Watched | Kind::Parent) {
                    ctx.submit_action::<MenuChoice>(MenuChoice::Hover(self.index));
                }
            }
            Update::FontsChanged => {
                self.line.clear();
                ctx.request_layout();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, _cross: Option<Length>) -> Length {
        fixed_height(axis, len_req, Self::height(), || {
            let (fcx, lcx) = ctx.text_contexts();
            let width = self.line.width(fcx, lcx, &self.label, text::Style::ui(size::SIZE_20));
            let icon = if self.leads() { size::SIZE_20 + size::GAP_MD } else { 0.0 };
            let check = if self.checkable || self.kind == Kind::Parent { size::SIZE_20 + size::GAP_MD } else { 0.0 };
            width.ceil() + size::PADDING_XS * 2.0 + icon + check
        })
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        if std::mem::take(&mut self.reveal) {
            ctx.request_scroll_to(size.to_rect());
        }
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        let hovered = (ctx.is_hovered() || self.current) && !self.disabled;
        if hovered {
            painter.fill(RoundedRect::from_rect(bounds, size::RADIUS_LG), t.bg_accent).draw();
        }
        let lead = if self.leads() { size::SIZE_20 + size::GAP_MD } else { 0.0 };
        if let Some(color) = self.swatch {
            let dot = Circle::new(Point::new(bounds.x0 + size::PADDING_XS + size::SIZE_20 / 2.0, bounds.center().y), size::SIZE_20 * 0.3);
            match color {
                Some(color) => painter.fill(dot, color).draw(),
                None => painter.stroke(&dot, &Stroke::new(1.4), t.icon_muted).draw(),
            }
        }
        if let Some(icon) = self.icon {
            let color = if self.disabled {
                t.text_disabled
            } else if hovered {
                t.icon_on_accent
            } else {
                t.icon_muted
            };
            icon.draw(painter, Point::new(bounds.x0 + size::PADDING_XS, bounds.y0 + size::PADDING_2XS), size::SIZE_20, 1.2, color);
        }
        let check = if self.checkable || self.kind == Kind::Parent { size::SIZE_20 + size::GAP_MD } else { 0.0 };
        let available = (bounds.width() - size::PADDING_XS * 2.0 - check - lead).max(0.0);
        let layout = self.line.layout(ctx, &self.label, available, text::Style::ui(size::SIZE_20));
        let color = if self.disabled {
            t.text_disabled
        } else if hovered {
            t.text_on_accent
        } else {
            t.text_secondary
        };
        let (left, top) = (bounds.x0 + size::PADDING_XS + lead, bounds.y0 + size::PADDING_2XS);
        if let Some(found) = &self.found {
            let x = |at, affinity| Cursor::from_byte_index(layout, at, affinity).geometry(layout, 0.0).x0;
            let mark = Rect::new(left + x(found.start, Affinity::Downstream), top, left + x(found.end, Affinity::Upstream), top + size::SIZE_20);
            painter.fill(RoundedRect::from_rect(mark, size::ROUNDED_SM), t.search_match_bg).draw();
        }
        render_text(painter, Affine::translate((left, top)), layout, &[color.into()], true);
        if self.checked || self.kind == Kind::Parent {
            let at = Point::new(bounds.x1 - size::PADDING_XS - size::SIZE_20, bounds.y0 + size::PADDING_2XS);
            let color = if hovered { t.icon_on_accent } else { t.icon_muted };
            let icon = if self.kind == Kind::Parent { icons::CHEVRON_RIGHT } else { icons::CHECK };
            icon.draw(painter, at, size::SIZE_20, 1.6, color);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::MenuItem
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.label.clone());
        if self.checked {
            node.set_selected(true);
        }
        node.add_action(Action::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
