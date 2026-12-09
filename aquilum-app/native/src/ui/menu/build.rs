use aquilum_core::text::matcher::{IGNORE_CASE, Matcher};
use masonry::core::{NewWidget, WidgetId};
use masonry::kurbo::{Rect, Size};
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::Flex;

use super::item::{Kind, MenuItem};
use super::layer::Search;
use super::sub::{Sub, Submenu, panel, searched};
use super::{Entry, Menu, icons};
use crate::ui::handle::Handle;
use crate::ui::scroll::ScrollArea;
use crate::ui::tokens::size;
use crate::ui::widgets::Rule;

const DIVIDER: f64 = size::BORDER_1 + 2.0 * size::SPACE_4;

pub(super) struct Row {
    pub(super) label: String,
    icon: Option<icons::Icon>,
    disabled: bool,
    divided: bool,
}

pub(super) fn lay<'a>(rows: &'a [Row], order: &'a [usize], query: &str, checked: Option<usize>, current: Option<usize>, kind: impl Fn(usize) -> Kind + 'a) -> impl Iterator<Item = (bool, NewWidget<MenuItem>)> + 'a {
    let matcher = Matcher::new(query.trim(), IGNORE_CASE);
    order.iter().enumerate().map(move |(at, &index)| {
        let row = &rows[index];
        let mut item = MenuItem::new(index, &row.label, row.icon, row.disabled, checked == Some(index), checked.is_some(), kind(index));
        item.current = current == Some(at);
        item.found = (!matcher.is_empty()).then(|| matcher.first(&row.label)).flatten();
        (matcher.is_empty() && at > 0 && row.divided, NewWidget::new(item))
    })
}

impl Menu {
    pub fn new(label: &str, items: &[&str]) -> NewWidget<Self> {
        Self::build(label, &plain_entries(items), None, None, &[], None, "")
    }

    pub fn entries(label: &str, entries: &[Entry<'_>]) -> NewWidget<Self> {
        Self::build(label, entries, None, None, &[], None, "")
    }

    pub fn searchable(label: &str, entries: &[Entry<'_>], hint: &str) -> NewWidget<Self> {
        Self::build(label, entries, None, None, &[], Some(hint), "")
    }

    pub fn with_submenus(label: &str, entries: &[Entry<'_>], subs: &[Submenu<'_>]) -> NewWidget<Self> {
        Self::build(label, entries, None, None, subs, None, "")
    }

    pub fn list(label: &str, items: &[&str], checked: usize, trigger: Rect) -> NewWidget<Self> {
        let mut menu = Self::build(label, &plain_entries(items), Some(checked), Some(trigger.width()), &[], None, "");
        menu.widget.max_height = size::MENU_LIST_MAX_HEIGHT;
        menu.widget.cap = size::MENU_LIST_MAX_HEIGHT;
        menu.widget.exclude = Some(trigger);
        menu
    }

    pub fn holding(mut menu: NewWidget<Self>, focused: WidgetId) -> NewWidget<Self> {
        menu.widget.holds = Some(focused);
        menu
    }

    pub fn offered(label: &str, items: &[&str], query: &str, focused: WidgetId) -> NewWidget<Self> {
        let mut menu = Self::holding(Self::build(label, &plain_entries(items), None, None, &[], None, query), focused);
        menu.widget.max_width = size::SUGGEST_MAX_WIDTH;
        menu.widget.max_height = size::SUGGEST_MAX_HEIGHT;
        menu.widget.cap = size::SUGGEST_MAX_HEIGHT;
        menu
    }

    pub fn dropdown(label: &str, items: &[&str], checked: usize, trigger: Rect, window: Size, width: f64) -> NewWidget<Self> {
        let mut menu = Self::list(label, items, checked, trigger);
        menu.widget.width = Some(width);
        menu.widget.max_width = width;
        menu.widget.max_height = (window.height - Self::dropdown_origin(trigger, window, width).y - size::SPACE_8).max(MenuItem::height());
        menu
    }

    fn build(label: &str, items: &[Entry<'_>], checked: Option<usize>, width: Option<f64>, subs: &[Submenu<'_>], hint: Option<&str>, query: &str) -> NewWidget<Self> {
        let rows: Vec<Row> = items.iter().map(|item| Row { label: item.label.to_owned(), icon: item.icon, disabled: item.disabled, divided: item.divided }).collect();
        let order: Vec<usize> = (0..rows.len()).collect();
        let kind = |index| {
            if subs.iter().any(|sub| sub.at == index) {
                Kind::Parent
            } else if subs.is_empty() {
                Kind::Plain
            } else {
                Kind::Watched
            }
        };
        let mut column = Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch);
        for (divided, item) in lay(&rows, &order, query, checked, hint.map(|_| 0), kind) {
            if divided {
                column = column.with_fixed(Rule::separator());
            }
            column = column.with_fixed(item);
        }
        let scroll = NewWidget::new(ScrollArea::new(panel(column)));
        let list = Handle::of(&scroll);
        let (child, search) = match hint {
            Some(hint) => {
                let (child, placeholder, field) = searched(hint, scroll);
                (child.erased(), Some(Search { placeholder, field, rows, shown: order, current: 0 }))
            }
            None => (scroll.erased(), None),
        };
        NewWidget::new(Menu {
            child: child.to_pod(),
            list,
            label: label.to_owned(),
            width,
            max_width: f64::INFINITY,
            max_height: f64::INFINITY,
            exclude: None,
            room: Rect::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY),
            trigger: None,
            natural: 0.0,
            cap: f64::INFINITY,
            subs: subs
                .iter()
                .map(|sub| {
                    let dividers = items.iter().take(sub.at + 1).skip(1).filter(|item| item.divided).count();
                    Sub::new(sub, sub.at as f64 * (MenuItem::height() + size::GAP_XS) + dividers as f64 * (DIVIDER + size::GAP_XS))
                })
                .collect(),
            main: Size::ZERO,
            holds: None,
            search,
        })
    }
}

fn plain_entries<'a>(items: &[&'a str]) -> Vec<Entry<'a>> {
    items.iter().map(|&label| Entry { label, icon: None, disabled: false, divided: false }).collect()
}
