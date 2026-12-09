use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx, PropertiesRef, PropertySet, RegisterCtx, Widget, WidgetPod};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size};
use masonry::layout::{LayoutSize, LenReq, Length};
use masonry::peniko::Color;
use masonry::properties::types::CrossAxisAlignment;
use masonry::properties::{Gap, Padding};
use masonry::widgets::Flex;

use super::grid::IconGrid;
use super::item::MenuItem;
use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;
use crate::ui::icons::Icon;
use crate::ui::scroll::ScrollArea;
use crate::ui::search::{self, Placeholder};
use crate::ui::tokens::size;
use crate::ui::widgets::{MaxContent, Rule, spaced};

pub struct Swatch<'a> {
    pub label: &'a str,
    pub color: Option<Color>,
    pub icon: Option<Icon>,
}

pub struct Submenu<'a> {
    pub at: usize,
    pub items: &'a [Swatch<'a>],
    pub checked: usize,
    pub columns: usize,
    pub search: Option<&'a str>,
}

pub(super) struct Sub {
    pub(super) at: usize,
    pub(super) top: f64,
    pub(super) panel: WidgetPod<Panel>,
    pub(super) shown: bool,
    pub(super) rect: Rect,
    pub(super) search: Option<(Handle<Placeholder>, Handle<ScrollArea<IconGrid>>)>,
}

pub(super) fn panel(column: Flex) -> NewWidget<Flex> {
    spaced(column, size::GAP_XS, size::PADDING_2XS)
}

fn column() -> Flex {
    Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch)
}

fn stacked(column: Flex) -> NewWidget<Flex> {
    let props = PropertySet::new().with(Gap::new(Length::px(size::GAP_XS))).with(Padding::from_vh(Length::px(size::PADDING_2XS), Length::ZERO));
    NewWidget::new(column).with_props(props)
}

pub(super) fn searched(hint: &str, body: NewWidget<impl Widget>) -> (NewWidget<Flex>, Handle<Placeholder>, Handle<TextEditor>) {
    let row = search::menu_box(hint.to_owned());
    (stacked(column().with_fixed(row.widget).with_fixed(Rule::separator()).with(body, 1.0)), row.placeholder, row.field)
}

impl Sub {
    pub(super) fn measure(&mut self, ctx: &mut MeasureCtx<'_>, limit: f64) -> Size {
        let width = ctx.max_content(&mut self.panel, Axis::Horizontal, None);
        let height = ctx.max_content(&mut self.panel, Axis::Vertical, Some(width)).get();
        let height = if self.search.is_some() { height.min(size::MENU_LIST_MAX_HEIGHT * 1.5).min(limit) } else { height };
        self.rect = Rect::from_origin_size(self.rect.origin(), Size::new(width.get(), height));
        self.rect.size()
    }

    pub(super) fn place(&mut self, ctx: &mut LayoutCtx<'_>, origin: Point) {
        self.rect = Rect::from_origin_size(origin, self.rect.size());
        ctx.run_layout(&mut self.panel, self.rect.size());
        ctx.place_child(&mut self.panel, origin);
    }

    pub(super) fn new(spec: &Submenu<'_>, top: f64) -> Self {
        let lead: Vec<Icon> = spec.items.iter().filter_map(|swatch| swatch.icon).collect();
        let (body, search) = if lead.is_empty() {
            let items = spec.items.iter().enumerate().map(|(index, swatch)| NewWidget::new(MenuItem::swatch(spec.at, index, swatch, spec.checked == index)));
            (panel(items.fold(column(), Flex::with_fixed)), None)
        } else {
            let grid = NewWidget::new(ScrollArea::new(NewWidget::new(IconGrid::new(spec.at, lead, spec.search.is_some(), spec.checked, spec.columns))));
            let handle = Handle::of(&grid);
            let cells = NewWidget::new(Flex::column().with(grid, 1.0)).with_props(PropertySet::new().with(Padding::from_vh(Length::ZERO, Length::px(size::PADDING_2XS))));
            match spec.search {
                Some(hint) => {
                    let (body, placeholder, _) = searched(hint, cells);
                    (body, Some((placeholder, handle)))
                }
                None => (stacked(column().with(cells, 1.0)), None),
            }
        };
        Sub { at: spec.at, top, panel: NewWidget::new(Panel(body.to_pod())).to_pod(), shown: false, rect: Rect::ZERO, search }
    }
}

pub(super) struct Panel(WidgetPod<Flex>);

impl Widget for Panel {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.0);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, cross: Option<Length>) -> Length {
        ctx.compute_length(&mut self.0, len_req.into(), LayoutSize::maybe(axis.cross(), cross), axis, cross)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.0, size);
        ctx.place_child(&mut self.0, Point::ORIGIN);
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        super::layer::paint_panel(painter, ctx.border_box());
    }

    fn accessibility_role(&self) -> Role {
        Role::Group
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, _node: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.0.id()])
    }
}
