use super::*;
use crate::ui::menu::{Submenu, Swatch};
use crate::ui::settings::controls::{Changed, DropdownButton};
use crate::ui::file_tree::Decor;
use crate::ui::palette;
use crate::ui::icons::{self, Icon};
use aquilum_core::search::paths::is_markdown;
use masonry::kurbo::Rect;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::app) enum FileCommand {
    NewNote,
    NewFolder,
    OpenTab,
    CopyLink,
    Wrap,
    Dissolve,
    Rename,
    Duplicate,
    Delete,
    Close,
    Color,
    Symbol,
    Undo,
}

impl FileCommand {
    fn menu(folder: bool, vault: bool, tab: bool, undo: bool) -> Vec<Self> {
        let files = !tab;
        let mut commands = Vec::new();
        if folder && files {
            commands.extend([Self::NewNote, Self::NewFolder]);
        }
        if !vault {
            commands.extend((!folder && files).then_some([Self::OpenTab, Self::CopyLink]).into_iter().flatten());
            commands.extend(files.then_some(Self::Wrap));
            commands.extend((folder && files).then_some(Self::Dissolve));
            commands.extend([Self::Rename, Self::Duplicate]);
            commands.extend(files.then_some([Self::Color, Self::Symbol]).into_iter().flatten());
            commands.push(Self::Delete);
            commands.extend(tab.then_some(Self::Close));
        }
        commands.extend((undo && files).then_some(Self::Undo));
        commands
    }

    fn group(self) -> u8 {
        match self {
            Self::NewNote | Self::NewFolder => 0,
            Self::OpenTab | Self::CopyLink => 1,
            Self::Wrap | Self::Dissolve => 2,
            Self::Rename | Self::Duplicate => 3,
            Self::Color | Self::Symbol => 4,
            Self::Delete => 5,
            Self::Close => 6,
            Self::Undo => 7,
        }
    }

    fn decor(self) -> Option<Decor> {
        match self {
            Self::Color => Some(Decor::Color),
            Self::Symbol => Some(Decor::Icon),
            _ => None,
        }
    }

    fn label(self, note: bool) -> (String, Icon) {
        match self {
            Self::NewNote => (t("fileTree.newNote"), icons::SQUARE_PEN),
            Self::NewFolder => (t("fileTree.newFolder"), icons::FOLDER_PLUS),
            Self::OpenTab => (t("fileTree.openTab"), icons::ARROW_UP_RIGHT),
            Self::CopyLink => (t(if note { "fileTree.copyNoteLink" } else { "fileTree.copyFileLink" }), icons::OUTGOING_LINKS),
            Self::Wrap => (t("fileTree.wrap"), icons::FOLDER_INPUT),
            Self::Dissolve => (t("fileTree.dissolve"), icons::FOLDER_OUTPUT),
            Self::Rename => (t("common.rename"), icons::PENCIL),
            Self::Duplicate => (t("common.duplicate"), icons::COPY),
            Self::Delete => (t("common.delete"), icons::TRASH),
            Self::Close => (t("tabs.close"), icons::X),
            Self::Color => (t("palette.color"), icons::PALETTE),
            Self::Symbol => (t("fileTree.icon"), icons::STAR),
            Self::Undo => (t("fileTree.undo"), icons::UNDO),
        }
    }
}

impl App {
    pub(super) fn open_file_menu(&mut self, root: &mut RenderRoot, targets: Vec<PathBuf>, clicked: PathBuf, folder: bool, at: Point, tab: Option<Uuid>) {
        let label = if tab.is_some() {
            t("tabs.actions")
        } else if folder {
            t("fileTree.folderActions")
        } else {
            t("fileTree.fileActions")
        };
        let vault = tab.is_none() && self.tree.root() == Some(clicked.as_path());
        let commands = FileCommand::menu(folder, vault, tab.is_some(), self.files_undo.any());
        let note = is_markdown(&clicked);
        let labels: Vec<(String, Icon)> = commands.iter().map(|command| command.label(note)).collect();
        let items: Vec<crate::ui::menu::Entry<'_>> = labels
            .iter()
            .enumerate()
            .map(|(index, (label, icon))| crate::ui::menu::Entry { label, icon: Some(*icon), disabled: false, divided: index > 0 && commands[index].group() != commands[index - 1].group() })
            .collect();
        let names: Vec<String> = std::iter::once(t("palette.none")).chain(palette::NAMES.iter().map(|name| palette::label(name))).collect();
        let theme = crate::ui::theme::current();
        let colors = std::iter::once(None).chain(palette::NAMES.iter().map(|name| palette::color(name, &theme)));
        let swatches: Vec<Swatch<'_>> = names.iter().zip(colors).map(|(label, color)| Swatch { label, color, icon: None }).collect();
        let (none, hint) = (t("fileTree.noIcon"), t("fileTree.findIcon"));
        let symbols = [Swatch { label: &none, color: None, icon: Some(icons::BAN) }];
        let subs: Vec<Submenu<'_>> = commands
            .iter()
            .enumerate()
            .filter_map(|(at, command)| {
                let decor = command.decor()?;
                let current = self.tree.decor(decor, &clicked).and_then(|name| decor.names().iter().position(|known| *known == name)).map_or(0, |at| at + 1);
                let (items, columns, search) = if decor == Decor::Color { (&swatches[..], 1, None) } else { (&symbols[..], 6, Some(hint.as_str())) };
                Some(Submenu { at, items, checked: current, columns, search })
            })
            .collect();
        let menu = Menu::with_submenus(&label, &items, &subs);
        self.show_menu(root, menu, Rect::from_points(at, at), |layer| Popup::FileMenu { layer, targets, clicked, tab, commands });
    }

    #[cfg(test)]
    pub(in crate::app) fn menu_item(&self, command: FileCommand) -> usize {
        let Some(Popup::FileMenu { commands, .. }) = &self.popup else { panic!("меню файла не открыто") };
        commands.iter().position(|each| *each == command).unwrap_or(usize::MAX)
    }

    fn file_command(&mut self, root: &mut RenderRoot, command: FileCommand, targets: Vec<PathBuf>, clicked: PathBuf, tab: Option<Uuid>) -> Outcome {
        match command {
            FileCommand::NewNote => return Outcome { title: self.create_note_in(root, &clicked), ..Outcome::default() },
            FileCommand::NewFolder => self.new_folder(root, &clicked, Vec::new()),
            FileCommand::OpenTab => return Outcome { title: self.open_in(root, clicked, true), ..Outcome::default() },
            FileCommand::CopyLink => {
                let name = if is_markdown(&clicked) { clicked.file_stem() } else { clicked.file_name() };
                crate::clipboard::copy(format!("[[{}]]", name.unwrap_or_default().to_string_lossy()));
            }
            FileCommand::Wrap => {
                if let Some(parent) = clicked.parent() {
                    self.new_folder(root, parent, targets);
                }
            }
            FileCommand::Dissolve => {
                self.commit_note();
                file_ops::dissolve(&self.workspace.core, &self.files_undo, targets.into_iter().filter(|path| path.is_dir()).collect());
            }
            FileCommand::Rename if tab.is_some() => self.start_tab_rename(root, &clicked),
            FileCommand::Rename => self.tree.start_rename(root, clicked),
            FileCommand::Duplicate => file_ops::duplicate_all(&self.workspace.core, &self.files_undo, targets),
            FileCommand::Delete => self.confirm_delete(root, targets),
            FileCommand::Close => {
                if let Some(tab) = tab {
                    self.tabs.close(tab);
                    self.show_active(root);
                    return Outcome { title: true, ..Outcome::default() };
                }
            }
            FileCommand::Undo => {
                self.undo_files();
            }
            FileCommand::Color | FileCommand::Symbol => {}
        }
        Outcome::default()
    }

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
            Some(Popup::FileMenu { layer, targets, clicked, tab, commands }) => {
                let Some(choice) = action.downcast_ref::<MenuChoice>() else {
                    if let Some(crate::ui::editor::TextAction::Changed(query)) = action.downcast_ref() {
                        Menu::search(root, layer, query);
                    }
                    self.popup = Some(Popup::FileMenu { layer, targets, clicked, tab, commands });
                    return Outcome::default();
                };
                if let MenuChoice::Hover(index) = choice {
                    if root.get_widget(layer).is_some() {
                        root.edit_widget(layer, |mut menu| Menu::show_sub(&mut menu.downcast(), *index));
                        self.popup = Some(Popup::FileMenu { layer, targets, clicked, tab, commands });
                    }
                    return Outcome::default();
                }
                if let MenuChoice::Item(_) | MenuChoice::Sub(..) = choice {
                    root.remove_layer(layer);
                }
                match choice {
                    MenuChoice::Sub(at, index) => {
                        if let Some(decor) = commands.get(*at).and_then(|command| command.decor()) {
                            self.tree.decorate(root, decor, &targets, index.checked_sub(1).and_then(|at| decor.names().get(at).copied()));
                        }
                    }
                    MenuChoice::Item(index) => {
                        if let Some(&command) = commands.get(*index) {
                            return self.file_command(root, command, targets, clicked, tab);
                        }
                    }
                    MenuChoice::Dismissed | MenuChoice::Hover(_) => {}
                }
            }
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
