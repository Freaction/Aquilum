use super::*;

impl App {
    pub fn on_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: ErasedAction) -> Outcome {
        if action.downcast_ref::<DialogAnswer>() == Some(&DialogAnswer::Closed) {
            root.remove_layer(id);
            return Outcome::default();
        }
        if self.on_suggest_pick(root, id, &action) || self.on_editor_menu(root, id, &action) || self.on_find_action(root, id, &action) || self.on_sash(root, id, &action) {
            return Outcome::default();
        }
        if let Some(outcome) = self.on_page_bar(root, id, &action) {
            return outcome;
        }
        if self.owns_reader_widget(id) {
            return self.on_reader_action(root, id, &action);
        }
        if matches!(self.popup, Some(Popup::Settings { .. })) {
            return self.on_settings_action(root, id, &action);
        }
        if self.lookup_layer() == Some(id) && action.downcast_ref::<DialogAnswer>() == Some(&DialogAnswer::Cancel) {
            self.close_lookup(root);
            return Outcome::default();
        }
        if matches!(self.popup, Some(Popup::Search(_))) {
            return self.on_search_action(root, id, &action);
        }
        if matches!(self.popup, Some(Popup::Templates(_))) {
            return self.on_templates_action(root, id, &action);
        }
        if matches!(self.popup, Some(Popup::Workspaces(_))) {
            return self.on_workspaces_action(root, id, &action);
        }
        if self.popup.is_some() {
            return self.on_popup_action(root, id, &action);
        }
        if self.on_update_bar(root, id, &action) || self.on_dictation_button(root, id, &action) {
            return Outcome::default();
        }
        if self.is_graph_widget(id) {
            let title = self.on_graph_action(root, id, &action);
            return Outcome { title, ..Outcome::default() };
        }
        if let Some(outcome) = self.on_panel_action(root, id, &action) {
            return outcome;
        }
        if let Some(outcome) = self.on_history_action(root, id, &action) {
            return outcome;
        }
        if let Some(outcome) = self.on_book_action(root, id, &action) {
            return outcome;
        }
        if let Some(outcome) = self.on_note_action(root, id, &action) {
            return outcome;
        }
        if let Some(titlebar) = action.downcast_ref::<TitlebarAction>() {
            return self.on_titlebar(root, titlebar);
        }
        if self.is_tab_rename_field(id) {
            match action.downcast_ref::<TextAction>() {
                Some(TextAction::Changed(text)) => {
                    self.tab_name_taken(root, text);
                }
                Some(TextAction::Entered(text)) if !self.tab_name_taken(root, text) => self.finish_tab_rename(root, Some(text)),
                Some(TextAction::Cancelled) => self.cancel_tab_rename(root),
                _ => {}
            }
            return Outcome::default();
        }
        if self.renaming_tab.is_some() && action.downcast_ref::<TextAction>().is_none() {
            self.finish_tab_rename(root, None);
        }
        if let Some(chrome) = &self.chrome
            && action.downcast_ref::<Pressed>().is_some()
        {
            if id == chrome.new_tab {
                return self.new_tab(root);
            }
            if id == chrome.close_tab {
                return self.close_active_tab(root);
            }
            if id == chrome.create_note {
                let title = self.new_note(root);
                return Outcome { title, ..Outcome::default() };
            }
            if id == chrome.open_file {
                self.open_search(root);
                return Outcome::default();
            }
            if id == chrome.workspaces {
                self.open_workspaces(root);
                return Outcome::default();
            }
            if id == chrome.vault_buttons.create {
                self.create_vault();
                return Outcome::default();
            }
            if id == chrome.vault_buttons.open {
                self.pick_workspace();
                return Outcome::default();
            }
        }
        let title = self.on_main_action(root, id, &action);
        Outcome { title, ..Outcome::default() }
    }

    pub fn pointer_event(&mut self, root: &mut RenderRoot, event: masonry::core::PointerEvent) -> bool {
        let mut menu = None;
        if let masonry::core::PointerEvent::Down(press) = &event {
            let at = press.state.position.to_logical::<f64>(press.state.scale_factor);
            let at = masonry::kurbo::Point::new(at.x, at.y);
            self.tree.press_outside(root, at);
            menu = self.tree.empty_menu(root, at).filter(|_| crate::ui::keymap::pointer::context(press.button));
        }
        let handled = root.handle_pointer_event(event).is_handled();
        if let Some(menu) = menu {
            self.on_tree_action(root, menu);
        }
        handled
    }

    pub(super) fn undo_files(&mut self) -> bool {
        let Some(workspace) = self.tree.root().map(Path::to_path_buf).filter(|_| self.files_undo.any()) else { return false };
        self.commit_note();
        self.files_undo.undo(&self.workspace.core, workspace);
        true
    }

    fn on_tree_action(&mut self, root: &mut RenderRoot, action: TreeAction) -> bool {
        match action {
            TreeAction::Open { path, new_tab } => return self.open_in(root, path, new_tab),
            TreeAction::Rename { from, to, then } => {
                self.rename_file(root, from.clone(), to.clone());
                return then.is_some_and(|then| self.on_tree_action(root, then.follow(&from, &to)));
            }
            TreeAction::CreateNote => return self.new_note(root),
            TreeAction::NewNote { folder } => return self.create_note_in(root, &folder),
            TreeAction::NewFolder { folder } => self.new_folder(root, &folder, Vec::new()),
            TreeAction::SortMenu { button } => self.open_sort_menu(root, button),
            TreeAction::Move { sources, target } => {
                self.commit_note();
                file_ops::move_all(&self.workspace.core, &self.files_undo, sources, target, None);
            }
            TreeAction::ContextMenu { targets, clicked, folder, at } => self.open_file_menu(root, targets, clicked, folder, at, None),
        }
        false
    }

    pub(super) fn on_main_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> bool {
        if let Some(action) = self.tree.on_action(root, id, action) {
            return self.on_tree_action(root, action);
        }
        let Some(chrome) = &self.chrome else { return false };
        if id == chrome.toggle_sidebar {
            self.set_sidebar(root, !self.visible_panels().0);
        } else if (id == chrome.settings || id == chrome.rail_settings) && action.downcast_ref::<Pressed>().is_some() {
            self.open_settings(root);
        } else if id == chrome.search_button && action.downcast_ref::<Pressed>().is_some() {
            self.open_search(root);
        } else if (id == chrome.tab_list && action.downcast_ref::<Pressed>().is_some()) || (id == chrome.tab_select.id() && action.downcast_ref::<crate::ui::settings::controls::Changed>().is_some()) {
            self.open_tabs_menu(root, id);
        } else if Some(id) == chrome.graph_button && action.downcast_ref::<Pressed>().is_some() {
            self.open_graph(root);
            return true;
        } else if Some(id) == chrome.home_button
            && action.downcast_ref::<Pressed>().is_some()
            && let Some(home) = self.home.clone()
        {
            return self.open_in(root, home, true);
        }
        false
    }
}
