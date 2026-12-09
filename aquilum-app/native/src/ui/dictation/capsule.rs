use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesRef, RegisterCtx, Widget, WidgetPod};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Insets, Point, Rect, RoundedRect, Size, Stroke};
use masonry::layout::{LenDef, LenReq, Length};

use super::METRICS;
use crate::ui::menu::{box_shadow, shadow_reach};
use crate::ui::theme;
use crate::ui::scroll::bar::THUMB_INSET;
use crate::ui::tokens::size;

const CLEARANCE: f64 = 4.0;
use crate::ui::widgets::MaxContent;

const DIVIDER: f64 = size::SIZE_16;
const NARROWEST: f64 = size::SIZE_48;

enum Item {
    Child { pod: WidgetPod<dyn Widget>, gap: f64, shrinks: bool },
    Divider { gap: f64 },
}

pub struct Capsule {
    items: Vec<Item>,
    height: f64,
    padding: (f64, f64),
    gap: f64,
    dividers: Vec<f64>,
}

impl Capsule {
    pub fn active() -> Self {
        Capsule { items: Vec::new(), height: METRICS.height, padding: (METRICS.padding, (METRICS.height - METRICS.button) / 2.0), gap: METRICS.gap, dividers: Vec::new() }
    }

    pub fn idle() -> Self {
        Capsule { items: Vec::new(), height: METRICS.idle, padding: (0.0, 0.0), gap: 0.0, dividers: Vec::new() }
    }

    fn push(mut self, child: NewWidget<impl Widget + ?Sized>, gap: f64, shrinks: bool) -> Self {
        let gap = if self.items.is_empty() { 0.0 } else { gap };
        self.items.push(Item::Child { pod: child.erased().to_pod(), gap, shrinks });
        self
    }

    pub fn with(self, child: NewWidget<impl Widget + ?Sized>) -> Self {
        let gap = self.gap;
        self.push(child, gap, false)
    }

    pub fn shrinking(self, child: NewWidget<impl Widget + ?Sized>) -> Self {
        let gap = self.gap;
        self.push(child, gap, true)
    }

    pub fn close(self, child: NewWidget<impl Widget + ?Sized>) -> Self {
        self.push(child, size::DICTATION_BUTTON_GAP, false)
    }

    pub fn divider(mut self) -> Self {
        self.items.push(Item::Divider { gap: self.gap });
        self
    }

    fn widths(&mut self, ctx: &mut impl MaxContent) -> (f64, f64) {
        let mut total = self.padding.0 + self.padding.1;
        let mut slack = 0.0;
        for item in &mut self.items {
            match item {
                Item::Divider { gap } => total += *gap + size::BORDER_1,
                Item::Child { pod, gap, shrinks } => {
                    let width = ctx.max_content(pod, Axis::Horizontal, None).get();
                    total += *gap + width;
                    if *shrinks {
                        slack += (width - NARROWEST).max(0.0);
                    }
                }
            }
        }
        (total, slack)
    }
}

impl Widget for Capsule {
    type Action = masonry::core::NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for item in &mut self.items {
            if let Item::Child { pod, .. } = item {
                ctx.register_child(pod);
            }
        }
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, _cross: Option<Length>) -> Length {
        if axis == Axis::Vertical {
            return Length::px(self.height);
        }
        let (natural, slack) = self.widths(ctx);
        Length::px(match len_req {
            LenReq::MinContent => natural - slack,
            LenReq::MaxContent => natural,
            LenReq::FitContent(space) => natural.min(space.get()).max(natural - slack),
        })
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size_: Size) {
        ctx.set_paint_insets(Insets::uniform(shadow_reach(theme::current().dictation_shadow)));
        let (natural, slack) = self.widths(ctx);
        let deficit = (natural - size_.width).clamp(0.0, slack);
        let mut x = self.padding.0;
        self.dividers.clear();
        for item in &mut self.items {
            match item {
                Item::Divider { gap } => {
                    self.dividers.push(x + *gap);
                    x += *gap + size::BORDER_1;
                }
                Item::Child { pod, gap, shrinks } => {
                    x += *gap;
                    let natural = ctx.max_content(pod, Axis::Horizontal, None).get();
                    let width = if *shrinks && slack > 0.0 { natural - deficit * (natural - NARROWEST).max(0.0) / slack } else { natural };
                    let height = ctx.max_content(pod, Axis::Vertical, Some(Length::px(width))).get().min(size_.height);
                    ctx.run_layout(pod, Size::new(width, height));
                    ctx.place_child(pod, Point::new(x, ((size_.height - height) / 2.0).round()));
                    x += width;
                }
            }
        }
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let t = theme::current();
        let bounds = ctx.content_box();
        let radius = bounds.height() / 2.0;
        let shape = RoundedRect::from_rect(bounds, radius);
        box_shadow(painter, shape, t.dictation_shadow);
        painter.fill(shape, t.dictation_bg).draw();
        for ring in t.shadow_ring {
            let inner = RoundedRect::from_rect(bounds.inset(-ring.spread / 2.0), radius - ring.spread / 2.0);
            painter.stroke(&inner, &Stroke::new(ring.spread), ring.color).draw();
        }
        let top = bounds.y0 + (bounds.height() - DIVIDER) / 2.0;
        for x in &self.dividers {
            painter.fill(Rect::new(bounds.x0 + x, top, bounds.x0 + x + size::BORDER_1, top + DIVIDER), t.border_default).draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Toolbar
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        self.items.iter().filter_map(|item| match item {
            Item::Child { pod, .. } => Some(pod.id()),
            Item::Divider { .. } => None,
        }).collect()
    }
}

pub struct Dock {
    child: WidgetPod<dyn Widget>,
}

impl Dock {
    pub fn new(child: NewWidget<impl Widget + ?Sized>) -> NewWidget<Self> {
        NewWidget::new(Dock { child: child.erased().to_pod() })
    }
}

impl Widget for Dock {
    type Action = masonry::core::NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, _cross: Option<Length>) -> Length {
        match (axis, len_req) {
            (Axis::Vertical, _) => Length::px(ctx.max_content(&mut self.child, Axis::Vertical, None).get() + size::DICTATION_INSET),
            (Axis::Horizontal, LenReq::FitContent(space)) => space,
            (Axis::Horizontal, _) => Length::px(ctx.max_content(&mut self.child, Axis::Horizontal, None).get() + size::DICTATION_INSET * 2.0 + CLEARANCE),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size_: Size) {
        let right = (size_.width - CLEARANCE).max(0.0);
        let room = (right - size::DICTATION_INSET * 2.0).max(0.0);
        let width = ctx.compute_length(&mut self.child, LenDef::FitContent(Length::px(room)), size_.into(), Axis::Horizontal, None).get();
        let height = ctx.max_content(&mut self.child, Axis::Vertical, Some(Length::px(width))).get();
        ctx.run_layout(&mut self.child, Size::new(width, height));
        ctx.place_child(&mut self.child, Point::new((right - size::DICTATION_INSET - width).max(0.0).round(), size_.height - size::DICTATION_INSET - height));
        ctx.set_clip_path(Rect::new(0.0, -size_.height, size_.width - size::SCROLLBAR_WIDTH + THUMB_INSET - size::BORDER_1, size_.height));
    }

    fn paint(&mut self, _ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, _painter: &mut Painter<'_>) {}

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}
