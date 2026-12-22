use super::*;
use crate::ui::settings::controls::{Changed, DropdownButton};

impl App {
    pub(super) fn open_sort_menu(&mut self, root: &mut RenderRoot, button: WidgetId) {
        let Some(trigger) = root.get_widget(button).map(|w| w.ctx().bounding_box()) else { return };
        let labels: Vec<String> = crate::ui::file_tree::Sort::ALL.iter().map(|s| t(s.label())).collect();
        let items: Vec<&str> = labels.iter().map(String::as_str).collect();
        let checked = crate::ui::file_tree::Sort::ALL.iter().position(|s| *s == self.tree.sort()).unwrap_or(0);
        let menu = Menu::list(&t("fileTree.sort"), &items, checked, trigger);
        mark_trigger(root, button, true);
        self.show_menu(root, menu, trigger, |layer| Popup::SortMenu { layer, button });
    }

    pub(super) fn open_tabs_menu(&mut self, root: &mut RenderRoot, button: WidgetId) {
        let Some(trigger) = root.get_widget(button).map(|w| w.ctx().bounding_box()) else { return };
        let titles: Vec<String> = self.tabs.tabs().iter().map(crate::tabs::Tab::label).collect();
        let items: Vec<&str> = titles.iter().map(String::as_str).collect();
        let checked = self.tabs.tabs().iter().position(|tab| tab.id == self.tabs.active_id()).unwrap_or(0);
        let width = crate::ui::tokens::size::TAB_LIST_WIDTH;
        let origin = Menu::dropdown_origin(trigger, self.window, width);
        let menu = Menu::dropdown(&t("tabs.list"), &items, checked, trigger, self.window, width);
        mark_trigger(root, button, true);
        self.show_layer(root, menu, origin, |layer| Popup::TabsMenu { layer, button });
    }

    fn dropdown_answer(&mut self, root: &mut RenderRoot, layer: WidgetId, button: WidgetId, id: WidgetId, action: &ErasedAction) -> Option<Option<usize>> {
        if id == button && (action.downcast_ref::<crate::ui::widgets::Pressed>().is_some() || action.downcast_ref::<Changed>().is_some()) {
            root.remove_layer(layer);
            mark_trigger(root, button, false);
            return Some(None);
        }
        let choice = action.downcast_ref::<MenuChoice>()?;
        if let MenuChoice::Item(_) = choice {
            root.remove_layer(layer);
        }
        mark_trigger(root, button, false);
        Some(match choice {
            MenuChoice::Item(index) => Some(*index),
            MenuChoice::Dismissed | MenuChoice::Hover(_) | MenuChoice::Sub(..) => None,
        })
    }

    fn pick_tab(&mut self, root: &mut RenderRoot, index: usize) -> Outcome {
        let Some(id) = self.tabs.tabs().get(index).map(|tab| tab.id) else { return Outcome::default() };
        self.on_titlebar(root, &crate::ui::titlebar::TitlebarAction::Select(id))
    }

    pub(super) fn on_popup_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Outcome {
        match self.popup.take() {
            Some(Popup::FileMenu(menu)) => return self.on_file_menu(root, menu, action),
            Some(Popup::Confirm(dialog, then)) => self.on_confirm(root, dialog, then, id, action),
            Some(Popup::Menu { layer, commands }) => return self.on_menu(root, layer, commands, id, action),
            Some(Popup::SortMenu { layer, button }) => match self.dropdown_answer(root, layer, button, id, action) {
                None => self.popup = Some(Popup::SortMenu { layer, button }),
                Some(chosen) => {
                    if let Some(sort) = chosen.and_then(|index| crate::ui::file_tree::Sort::ALL.get(index)) {
                        self.tree.set_sort(root, *sort);
                    }
                }
            },
            Some(Popup::TabsMenu { layer, button }) => match self.dropdown_answer(root, layer, button, id, action) {
                None => self.popup = Some(Popup::TabsMenu { layer, button }),
                Some(chosen) => return chosen.map_or_else(Outcome::default, |index| self.pick_tab(root, index)),
            },
            Some(Popup::Viewer { layer }) => {
                if matches!(action.downcast_ref(), Some(crate::ui::viewer::ViewerAction::Closed)) {
                    root.remove_layer(layer);
                } else {
                    self.popup = Some(Popup::Viewer { layer });
                }
            }
            Some(popup @ (Popup::Settings { .. } | Popup::Search(_) | Popup::Templates(_) | Popup::Workspaces(_))) => self.popup = Some(popup),
            None => {}
        }
        Outcome::default()
    }

    fn on_menu(&mut self, root: &mut RenderRoot, layer: WidgetId, commands: Vec<MenuCommand>, id: WidgetId, action: &ErasedAction) -> Outcome {
        match action.downcast_ref::<MenuChoice>() {
            Some(&MenuChoice::Item(item)) => self.menu_choice(root, layer, &commands, item),
            Some(MenuChoice::Dismissed) => {
                if let Some(&MenuCommand::Slash { editor, .. }) = commands.first()
                    && root.focused_widget().is_none_or(|focused| !root.has_widget(focused))
                {
                    root.focus_on(Some(editor));
                }
                Outcome::default()
            }
            Some(_) => Outcome::default(),
            None => {
                let field = root.get_widget(layer).and_then(|menu| menu.downcast::<Menu>()?.inner().search_field());
                if let Some(crate::ui::editor::TextAction::Changed(query)) = action.downcast_ref().filter(|_| field == Some(id)) {
                    Menu::search(root, layer, query);
                    if Menu::chosen(root, layer).is_none() && matches!(commands.first(), Some(MenuCommand::Slash { .. })) {
                        self.leave_commands(root, layer, &commands, query);
                        return Outcome::default();
                    }
                }
                self.popup = Some(Popup::Menu { layer, commands });
                Outcome::default()
            }
        }
    }

    pub(super) fn menu_choice(&mut self, root: &mut RenderRoot, layer: WidgetId, commands: &[MenuCommand], item: usize) -> Outcome {
        root.remove_layer(layer);
        match commands.get(item) {
            Some(&MenuCommand::Version(index, command)) => self.version_command(root, index, command),
            Some(&MenuCommand::DictationSource(key)) => self.choose_dictation_source(root, key),
            Some(&MenuCommand::Table(command)) => self.table_command(root, command),
            Some(&MenuCommand::Note(command)) => return self.note_command(root, command),
            Some(&MenuCommand::Cover(action)) => self.cover_action(root, action),
            Some(&MenuCommand::Book(command)) => self.book_command(root, command),
            Some(&MenuCommand::Slash { editor, slash, index }) => self.slash_command(root, editor, slash, index),
            None => {}
        }
        Outcome::default()
    }
}

fn mark_trigger(root: &mut RenderRoot, button: WidgetId, open: bool) {
    root.edit_widget(button, |mut w| {
        if let Some(mut icon) = w.try_downcast::<crate::ui::widgets::IconButton>() {
            crate::ui::widgets::IconButton::set_pressed(&mut icon, open);
        } else if let Some(mut field) = w.try_downcast::<DropdownButton>() {
            DropdownButton::set_open(&mut field, open);
        }
    });
}
