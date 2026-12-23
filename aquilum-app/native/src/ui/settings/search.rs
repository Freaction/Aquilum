use aquilum_core::settings::models::AppConfig;
use aquilum_core::text::matcher::Terms;
use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, NewWidget, PropertySet, WidgetId};
use masonry::layout::Length;
use masonry::properties::Padding;
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::{Flex, SizedBox};

use super::schema::{self, Context, Row, Section};
use super::{Parts, SettingsDialog};
use crate::i18n::t;
use crate::ui::editor::TextAction;
use crate::ui::handle::Handle;
use crate::ui::icons;
use crate::ui::scroll::ScrollArea;
use crate::ui::search::empty_state_with;
use crate::ui::tokens::size;
use crate::ui::widgets::{ItemButton, Label, Pressed, spaced};

pub struct Entry {
    label: String,
    description: String,
}

pub type Index = Vec<(Section, Vec<Entry>)>;

#[derive(Clone)]
pub struct Tab {
    pub id: WidgetId,
    pub section: Section,
    pub entry: Option<(String, usize)>,
}

pub fn index(config: &AppConfig, mut ctx: Context) -> Index {
    let workspace = ctx.workspace.take();
    let entries = |&section: &Section| {
        ctx.workspace = workspace.clone().filter(|_| !matches!(section, Section::Trash | Section::History));
        let mut entries = Vec::new();
        for block in schema::blocks(section, config, &ctx) {
            entries.push(Entry { label: block.title, description: String::new() });
            collect(block.rows, &mut entries);
        }
        (section, entries)
    };
    Section::ALL.iter().map(entries).collect()
}

fn collect(rows: Vec<Row>, entries: &mut Vec<Entry>) {
    for row in rows {
        entries.push(Entry { label: row.label, description: row.description.unwrap_or_default() });
        collect(row.nested, entries);
    }
}

fn found(entries: &[Entry], section: &str, terms: &Terms) -> Vec<(String, usize)> {
    let nth = |at: usize| entries[..at].iter().filter(|other| other.label == entries[at].label).count();
    let hit = |entry: &Entry| entry.label != section && terms.matches(&[&entry.label, &entry.description]);
    entries.iter().enumerate().filter(|(_, entry)| hit(entry)).map(|(at, entry)| (entry.label.clone(), nth(at))).collect()
}

pub(super) fn nav(section: Section, compact: bool, index: &Index, terms: Option<&Terms>) -> (NewWidget<Flex>, Vec<Tab>) {
    let height = Length::px(if compact { size::SIZE_48 } else { size::SIZE_32 });
    let mut column = Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch);
    let mut tabs = Vec::new();
    let marks = |text: &str| terms.map_or_else(Vec::new, |terms| terms.marks(text));
    let mut add = |button: ItemButton, left: f64, section, entry| {
        let button = NewWidget::new(button);
        tabs.push(Tab { id: button.id(), section, entry });
        let inset = Padding { left: Length::px(left), ..Padding::ZERO };
        let tab = NewWidget::new(SizedBox::new(button).height(height)).with_props(PropertySet::new().with(inset));
        column = std::mem::replace(&mut column, Flex::column()).with_fixed(tab);
    };
    for &item in Section::ALL {
        let label = item.label();
        let entries = index.iter().find(|(section, _)| *section == item).map_or(&[][..], |(_, entries)| entries);
        let hits = terms.map_or_else(Vec::new, |terms| found(entries, &label, terms));
        if hits.is_empty() && terms.is_some_and(|terms| !terms.matches(&[&label])) {
            continue;
        }
        add(ItemButton::new(item.icon(), label.as_str()).marks(marks(&label)).active(item == section), 0.0, item, None);
        for hit in hits {
            add(ItemButton::new(None, hit.0.as_str()).marks(marks(&hit.0)), size::SIDEBAR_ICON_SIZE + size::SIDEBAR_ITEM_GAP, item, Some(hit));
        }
    }
    if tabs.is_empty() {
        return (empty_state_with(icons::SEARCH_X, &t("search.noResults"), None, None), tabs);
    }
    (spaced(column, size::SPACE_2, size::SPACE_8), tabs)
}

impl SettingsDialog {
    pub fn find(&mut self, root: &mut RenderRoot, query: &str) {
        self.terms = Terms::new(query);
        self.show_nav(root);
        self.list.edit(root, |mut area| ScrollArea::set_offset(&mut area, 0.0));
        self.mark(root);
    }

    pub(super) fn show_nav(&mut self, root: &mut RenderRoot) {
        let (column, nav) = nav(self.section, self.screen.compact, &self.index, self.terms.as_ref());
        self.list.edit(root, |mut area| ScrollArea::set_child(&mut area, column));
        self.nav = nav;
    }

    pub fn show(&mut self, root: &mut RenderRoot, (column, parts): (NewWidget<Flex>, Parts)) {
        (self.bindings, self.labels) = (parts.bindings, parts.labels);
        self.content.edit(root, |mut area| ScrollArea::set_child(&mut area, column));
        self.mark(root);
    }

    fn mark(&self, root: &mut RenderRoot) {
        for label in self.labels.iter().flatten() {
            let stale = label.get(root).and_then(|label| {
                let marks = self.terms.as_ref().map_or_else(Vec::new, |terms| terms.marks(label.inner().text()));
                (marks != label.inner().marks()).then_some(marks)
            });
            if let Some(marks) = stale {
                label.edit(root, |mut label| Label::set_marks(&mut label, marks));
            }
        }
    }

    pub fn pressed(&self, id: WidgetId, action: &ErasedAction) -> Option<Tab> {
        if id == self.filter.field.id() {
            let entered = self.terms.is_some() && matches!(action.downcast_ref(), Some(TextAction::Entered(_)));
            return self.nav.iter().find(|tab| tab.entry.is_some()).or(self.nav.first()).filter(|_| entered).cloned();
        }
        self.nav.iter().find(|tab| tab.id == id && action.downcast_ref::<Pressed>().is_some()).cloned()
    }

    pub fn open(&mut self, root: &mut RenderRoot, tab: &Tab) {
        for item in &self.nav {
            root.edit_widget(item.id, |mut button| ItemButton::set_active(&mut button.downcast(), item.id == tab.id));
        }
        self.show_list(root, false);
        let Some((name, nth)) = &tab.entry else { return };
        let named = |row: &&Vec<Handle<Label>>| row[0].get(root).is_some_and(|label| label.inner().text() == name);
        let Some(row) = self.labels.iter().filter(named).nth(*nth) else { return };
        let (Some(label), Some(area)) = (row[0].get(root), self.content.get(root)) else { return };
        let top = label.ctx().bounding_box().y0 - area.ctx().bounding_box().y0 + area.inner().offset() - size::GAP_XL;
        self.content.edit(root, |mut area| ScrollArea::glide_to(&mut area, top));
        for label in row {
            label.edit(root, |mut label| Label::flash(&mut label));
        }
    }
}
