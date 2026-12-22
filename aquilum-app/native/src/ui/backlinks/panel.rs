use masonry::core::{NewWidget, WidgetId};
use masonry::kurbo::Axis;
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::{Flex, SizedBox};

use super::modes::ModeBar;
use crate::i18n::t;
use crate::links::Mode;
use crate::ui::handle::Handle;
use crate::ui::scroll::HScroll;
use crate::ui::titlebar::DragArea;
use crate::ui::widgets::{Collapse, Edge, Edged, Modes, Rule, Sash, Slot};
use crate::ui::{icons, style, theme};

pub struct Panel {
    pub modes: Modes<Mode>,
    pub body: Handle<Slot>,
    pub sash: WidgetId,
}

pub fn panel(mode: Mode, has_analysis: bool, width: f64, open: bool, from: bool) -> (NewWidget<Collapse>, Handle<Collapse>, Panel) {
    let mut entries = vec![
        (Mode::Outline, icons::TABLE_OF_CONTENTS, t("backlinks.outlineTab")),
        (Mode::Backlinks, icons::BACKLINKS, t("backlinks.backlinksTab")),
        (Mode::Outgoing, icons::OUTGOING_LINKS, t("backlinks.outgoingTab")),
    ];
    if has_analysis {
        entries.push((Mode::Analysis, icons::GRAPH_ANALYSIS, t("analysis.tab")));
    }
    entries.push((Mode::History, icons::HISTORY, t("backlinks.historyTab")));
    let (buttons, modes) = Modes::row(entries, mode);
    let header = DragArea::new(NewWidget::new(SizedBox::new(ModeBar::new(HScroll::new(buttons.erased())))).with_class(style::TABS));
    let body = Slot::new(NewWidget::new(Flex::column()).erased());
    let body_handle = Handle::of(&body);
    let column = Flex::column()
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .with_fixed(header)
        .with_fixed(Rule::frame(Axis::Horizontal))
        .with(body, 1.0);
    let column = NewWidget::new(column).with_class(style::SIDEBAR);
    let row = Flex::row()
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .with_fixed(Rule::frame(Axis::Vertical))
        .with(column, 1.0);
    let sash = Sash::new();
    let sash_id = sash.id();
    let content = Edged::new(NewWidget::new(row).erased(), sash, Edge::Left);
    let sized = Collapse::new(content.erased(), width, open, from, || theme::current().sidebar_bg);
    let handle = Handle::of(&sized);
    (sized, handle, Panel { modes, body: body_handle, sash: sash_id })
}
