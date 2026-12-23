use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesRef, PropertySet, RegisterCtx, Widget, WidgetPod};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Size};
use masonry::layout::{Dim, LenDef, LenReq, Length};
use masonry::properties::Dimensions;

use crate::ui::tokens::size;
use crate::ui::widgets::{Facts, MaxContent, Slot};

const INSET: f64 = size::DICTATION_INSET;

pub struct Dock {
    facts: WidgetPod<Facts>,
    dictation: WidgetPod<Slot>,
}

impl Dock {
    pub fn new(facts: NewWidget<Facts>, dictation: NewWidget<Slot>) -> NewWidget<Self> {
        NewWidget::new(Dock { facts: facts.to_pod(), dictation: dictation.to_pod() }).with_props(PropertySet::new().with(Dimensions::new(Dim::Stretch, Dim::MaxContent)))
    }
}

impl Widget for Dock {
    type Action = masonry::core::NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.facts);
        ctx.register_child(&mut self.dictation);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        Length::px(match axis {
            Axis::Horizontal => 0.0,
            Axis::Vertical => ctx.max_content(&mut self.dictation, axis, None).get().max(Facts::HEIGHT) + INSET,
        })
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let room = (size.width - INSET * 2.0).max(0.0);
        let width = ctx.compute_length(&mut self.dictation, LenDef::FitContent(Length::px(room)), size.into(), Axis::Horizontal, None).get();
        let height = ctx.max_content(&mut self.dictation, Axis::Vertical, Some(Length::px(width))).get();
        ctx.run_layout(&mut self.dictation, Size::new(width, height));
        let left = (size.width - INSET - width).max(0.0).round();
        ctx.place_child(&mut self.dictation, Point::new(left, size.height - INSET - height));
        let facts = ctx.max_content(&mut self.facts, Axis::Horizontal, None).get();
        let fits = Facts::INSET * 2.0 + facts <= left;
        ctx.set_stashed(&mut self.facts, !fits);
        if fits {
            ctx.run_layout(&mut self.facts, Size::new(facts, Facts::HEIGHT));
            ctx.place_child(&mut self.facts, Point::new(Facts::INSET, size.height - Facts::INSET - Facts::HEIGHT));
        }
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
        ChildrenIds::from_slice(&[self.facts.id(), self.dictation.id()])
    }
}
