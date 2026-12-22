use masonry::core::{NewWidget, PropertySet, Widget, WidgetId};
use masonry::kurbo::Axis;
use masonry::layout::Length;
use masonry::properties::types::CrossAxisAlignment;
use masonry::properties::{Gap, Padding};
use masonry::widgets::{Flex, SizedBox};

use super::frame::on_sidebar;
use super::handle::Handle;
use super::titlebar::panel_header;
use super::tokens::size;
use super::widgets::{Collapse, IconButton, RAIL_WIDTH, Rule, Slot};
use super::{icons, style};
use crate::i18n;
use crate::ui::keymap::Command;

pub(super) struct Rail {
    pub(super) widget: NewWidget<Collapse>,
    pub(super) handle: Handle<Collapse>,
    pub(super) toggle_sidebar: WidgetId,
    pub(super) search_button: WidgetId,
    pub(super) home_slot: Handle<Slot>,
    pub(super) home_button: Option<WidgetId>,
    pub(super) graph_button: Option<WidgetId>,
}

pub fn home_widget(show: bool) -> (NewWidget<dyn Widget>, Option<WidgetId>) {
    if !show {
        return (NewWidget::new(SizedBox::empty().height(Length::ZERO)).erased(), None);
    }
    let button = NewWidget::new(IconButton::new(icons::HOUSE, i18n::t("rail.home")).beside());
    let id = button.id();
    (button.erased(), Some(id))
}

pub fn sidebar_label(open: bool) -> &'static str {
    if open { "rail.hideSidebar" } else { "rail.showSidebar" }
}

pub(super) fn rail(sidebar_open: bool, home: bool, focus_mode: bool) -> Rail {
    let toggle = NewWidget::new(IconButton::new(icons::PANEL_LEFT, i18n::t(sidebar_label(sidebar_open))).beside());
    let (home, home_button) = home_widget(home);
    let home = Slot::fit(home);
    let home_slot = Handle::of(&home);
    let toggle_sidebar = toggle.id();
    let graph_rail = NewWidget::new(IconButton::new(icons::NETWORK, i18n::t("rail.graph")).beside());
    let graph_button = Some(graph_rail.id());
    let search = NewWidget::new(IconButton::new(icons::SEARCH, i18n::t("rail.search")).keys(Command::QuickOpen).beside());
    let search_button = search.id();
    let tools = Flex::column().cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(search).with_fixed(home).with_fixed(graph_rail);
    let inset = |vertical| Padding { right: Length::px(size::SPACE_4 - size::BORDER_1), ..Padding::from_vh(Length::px(vertical), Length::px(size::SPACE_4)) };
    let header = panel_header(SizedBox::new(toggle), inset(size::SPACE_4));
    let tools = NewWidget::new(tools).with_props(
        PropertySet::new()
            .with(Gap::new(Length::px(size::SPACE_4)))
            .with(inset(size::SPACE_8)),
    );
    let column = Flex::column()
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .with_fixed(header)
        .with_fixed(Rule::frame(Axis::Horizontal))
        .with(tools, 1.0);
    let rail = Flex::row().cross_axis_alignment(CrossAxisAlignment::Stretch).with(NewWidget::new(column), 1.0).with_fixed(Rule::frame(Axis::Vertical));
    let rail = NewWidget::new(rail).with_class(style::SIDEBAR).erased();
    let widget = Collapse::new(rail, RAIL_WIDTH, !focus_mode, !focus_mode, on_sidebar);
    let handle = Handle::of(&widget);
    Rail { widget, handle, toggle_sidebar, search_button, home_slot, home_button, graph_button }
}
