use std::path::Path;

use masonry::app::RenderRoot;
use masonry::core::{NewWidget, Widget, WidgetId};

use super::super::App;
use crate::file_ops;
use crate::ui::settings::controls::DropdownButton;
use crate::ui::titlebar::{TabButton, TabRename, TabStrip};

impl App {
    pub(in crate::app) fn tab_widgets(&mut self) -> Vec<NewWidget<dyn Widget>> {
        let active = self.tabs.active_id();
        self.rename_field = None;
        let mut widgets = Vec::new();
        for tab in self.tabs.tabs() {
            let title = tab.label();
            if self.renaming_tab == Some(tab.id) {
                let (widget, field) = TabRename::new(&title);
                self.rename_field = Some(field);
                widgets.push(widget.erased());
            } else {
                let icon = match &tab.content {
                    crate::tabs::Content::Graph => Some(crate::ui::icons::NETWORK),
                    crate::tabs::Content::Book(book) => Some(match crate::images::file_kind(&book.file) {
                        Some(crate::images::MediaKind::Image) => crate::ui::icons::IMAGE,
                        Some(crate::images::MediaKind::Video) => crate::ui::icons::FILM,
                        None => crate::ui::icons::BOOK_OPEN,
                    }),
                    _ => None,
                };
                widgets.push(TabButton::new(tab.id, &title, tab.id == active, tab.path().is_some(), icon).erased());
            }
        }
        widgets
    }

    pub(in crate::app) fn refresh_tabs(&mut self, root: &mut RenderRoot) {
        if let Some(session) = &mut self.session {
            session.save(&self.workspace.core, &mut self.tabs);
        }
        let widgets = self.tab_widgets();
        if let Some(chrome) = &self.chrome {
            let active = self.tabs.active_index();
            chrome.tab_strip.edit(root, |mut strip| TabStrip::set_tabs(&mut strip, widgets, active));
            chrome.tab_select.edit(root, |mut select| DropdownButton::set_label(&mut select, &self.tabs.active().label()));
        }
        if let Some(field) = self.rename_field {
            field.focus_all(root);
        }
    }

    pub(in crate::app) fn start_tab_rename(&mut self, root: &mut RenderRoot, path: &Path) {
        let Some(tab) = self.tabs.tabs().iter().find(|t| t.path() == Some(path)) else { return };
        self.renaming_tab = Some(tab.id);
        self.refresh_tabs(root);
    }

    pub(in crate::app) fn tab_name_taken(&self, root: &mut RenderRoot, input: &str) -> bool {
        let (Some(field), Some(from)) = (self.rename_field, self.renaming_path()) else { return false };
        field.taken(root, from, file_ops::rename_target(from, input))
    }

    fn renaming_path(&self) -> Option<&Path> {
        self.tabs.tabs().iter().find(|tab| Some(tab.id) == self.renaming_tab)?.path()
    }

    pub(in crate::app) fn finish_tab_rename(&mut self, root: &mut RenderRoot, input: Option<&str>) {
        let path = self.renaming_path().map(Path::to_path_buf);
        if self.renaming_tab.take().is_none() {
            return;
        }
        let field = self.rename_field.take();
        let input = input.map(str::to_owned).or_else(|| field.and_then(|f| f.get(root)).map(|f| f.inner().text()));
        if let (Some(input), Some(from)) = (input, path)
            && let Some((to, _)) = file_ops::rename_target(&from, &input).filter(|(to, _)| !file_ops::taken(&from, to))
        {
            self.rename_file(root, from, to);
        }
        self.refresh_tabs(root);
    }

    pub(in crate::app) fn cancel_tab_rename(&mut self, root: &mut RenderRoot) {
        self.rename_field = None;
        if self.renaming_tab.take().is_some() {
            self.refresh_tabs(root);
        }
    }

    pub(in crate::app) fn is_tab_rename_field(&self, id: WidgetId) -> bool {
        self.rename_field.is_some_and(|field| field.id() == id)
    }
}
