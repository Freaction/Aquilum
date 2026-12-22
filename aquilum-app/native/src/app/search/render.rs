use aquilum_core::search::hits::query_matcher;
use aquilum_core::search::models::SearchIndexState;
use aquilum_core::text::matcher::Matcher;
use masonry::app::RenderRoot;
use masonry::core::{NewWidget, PropertySet};
use masonry::layout::Length;
use masonry::properties::Padding;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use masonry::widgets::Flex;

use super::App;
use crate::i18n::{plural, t, t_with};
use crate::system::DESKTOP;
use crate::ui::handle::Handle;
use crate::ui::icons;
use crate::ui::progress::{Progress, Task};
use crate::ui::scroll::ScrollArea;
use crate::ui::search::{self, CardData, Placeholder, ResultCard};
use crate::ui::tokens::size;
use crate::ui::widgets::{Slot, TextButton, Variant};

fn marks(matcher: &Matcher, text: &str) -> Vec<(usize, usize)> {
    matcher.find_all(text).into_iter().map(|found| (found.start, found.end)).collect()
}

impl App {
    pub(super) fn show_placeholder(&mut self, root: &mut RenderRoot) {
        let Some(state) = self.searching() else { return };
        let empty_query = state.query.is_empty();
        state.placeholder.edit(root, |mut p| Placeholder::set_empty(&mut p, empty_query));
    }

    pub(super) fn render_search(&mut self, root: &mut RenderRoot) {
        let has_workspace = self.tree.root().is_some();
        let Some(state) = self.searching() else { return };
        let indexing = state.status.as_ref().is_some_and(|s| s.state == SearchIndexState::Indexing);
        let error = state.failed || state.status.as_ref().is_some_and(|s| s.state == SearchIndexState::Error);
        let empty = |icon, title: &str, description: String| search::empty_state(icon, &t(title), &description);
        let mut cards = Vec::new();
        state.create = None;
        let widget: NewWidget<Flex> = if !has_workspace {
            empty(icons::FOLDER_SEARCH, "search.noFolder", t("search.noFolderHint"))
        } else if error {
            empty(icons::DATABASE_ZAP, "search.unavailable", t("search.unavailableHint"))
        } else if state.query.trim().is_empty() {
            empty(icons::SEARCH, "search.title", t("search.titleHint"))
        } else if state.results.is_empty() && indexing {
            let scanned = state.status.as_ref().map_or(0, |s| s.scanned_documents).to_string();
            let note = t_with("search.indexingHint", &[("count", &scanned)]);
            let task = Task { icon: icons::SEARCH, title: t("search.index"), detail: t("search.indexing"), percent: None, note, hint: String::new() };
            NewWidget::new(Flex::column().main_axis_alignment(MainAxisAlignment::Center).cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(Progress::inline(task)))
        } else if state.results.is_empty() && DESKTOP {
            empty(icons::SEARCH_X, "search.noResults", t_with("search.createHint", &[("shortcut", "Shift + ↵")]))
        } else if state.results.is_empty() {
            let create = NewWidget::new(TextButton::new(t("editor.createNote"), Variant::Primary));
            state.create = Some(create.id());
            search::empty_state_with(icons::SEARCH_X, &t("search.noResults"), None, Some(create.erased()))
        } else {
            let matcher = query_matcher(&state.terms);
            let widgets: Vec<_> = state
                .results
                .iter()
                .enumerate()
                .map(|(index, result)| {
                    let data = CardData {
                        title_marks: marks(&matcher, &result.title),
                        extension_marks: marks(&matcher, &result.extension),
                        snippet_marks: marks(&matcher, &result.snippet),
                        title: result.title.clone(),
                        extension: result.extension.clone(),
                        snippet: result.snippet.clone(),
                        count: plural("search.matches", result.match_count as u64),
                    };
                    ResultCard::new(data, index == state.selected)
                })
                .collect();
            let (list, ids) = search::results_list(widgets);
            cards = ids;
            list
        };
        let widget = if cards.is_empty() { widget.with_props(PropertySet::new().with(Padding::all(Length::px(size::SPACE_8)))) } else { widget };
        let area = NewWidget::new(ScrollArea::new(widget).fill(true));
        state.list = (!cards.is_empty()).then(|| Handle::of(&area));
        state.cards = cards;
        state.body.edit(root, |mut slot| Slot::set_child(&mut slot, area.erased()));
        self.show_placeholder(root);
    }
}
