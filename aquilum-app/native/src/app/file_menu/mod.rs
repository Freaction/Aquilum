mod command;

use super::*;
use crate::ui::menu::{Entry, Row, Submenu, Swatch};
use crate::ui::file_tree::{Decor, ON};
use crate::ui::palette;
use crate::ui::icons;
use aquilum_core::search::paths::is_markdown;
use masonry::kurbo::Rect;

pub(in crate::app) use command::{FileCommand, SENDING};

pub(in crate::app) struct FileMenu {
    pub(in crate::app) layer: WidgetId,
    pub(in crate::app) targets: Vec<PathBuf>,
    pub(in crate::app) clicked: PathBuf,
    pub(in crate::app) tab: Option<Uuid>,
    pub(in crate::app) commands: Vec<FileCommand>,
    pub(in crate::app) search: Option<Box<super::search::SearchState>>,
}

impl App {
    pub(super) fn open_file_menu(&mut self, root: &mut RenderRoot, targets: Vec<PathBuf>, clicked: PathBuf, folder: bool, at: Point, tab: Option<Uuid>) {
        let vault = tab.is_none() && self.tree.root() == Some(clicked.as_path());
        let pin = self.pin_offer(&clicked);
        let commands = FileCommand::menu(folder, vault, tab.is_some(), pin, self.files_undo.any());
        self.show_file_menu(root, commands, targets, clicked, at, tab);
    }

    pub(super) fn show_file_menu(&mut self, root: &mut RenderRoot, commands: Vec<FileCommand>, targets: Vec<PathBuf>, clicked: PathBuf, at: Point, tab: Option<Uuid>) {
        let title = if tab.is_some() {
            "tabs.actions"
        } else if commands.contains(&FileCommand::NewNote) {
            "fileTree.folderActions"
        } else {
            "fileTree.fileActions"
        };
        let note = is_markdown(&clicked);
        let rows: Vec<Row<u8>> = commands.iter().map(|command| (command.label(note), false, command.group())).collect();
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
        let menu = Menu::with_submenus(&t(title), &Entry::grouped(&rows), &subs);
        let search = match self.popup.take() {
            Some(Popup::Search(state)) => Some(Box::new(state)),
            _ => None,
        };
        self.show_menu(root, menu, Rect::from_points(at, at), |layer| Popup::FileMenu(FileMenu { layer, targets, clicked, tab, commands, search }));
    }

    pub(in crate::app) fn pin_offer(&self, path: &Path) -> Option<bool> {
        self.holds(path).then(|| self.tree.decor(Decor::Bookmark, path).is_none())
    }

    #[cfg(test)]
    pub(in crate::app) fn file_menu(&self) -> Option<&FileMenu> {
        if let Some(Popup::FileMenu(menu)) = &self.popup { Some(menu) } else { None }
    }

    #[cfg(test)]
    pub(in crate::app) fn menu_item(&self, command: FileCommand) -> usize {
        self.file_menu().expect("меню файла не открыто").commands.iter().position(|each| *each == command).unwrap_or(usize::MAX)
    }

    pub(in crate::app) fn file_command(&mut self, root: &mut RenderRoot, command: FileCommand, targets: Vec<PathBuf>, clicked: PathBuf, tab: Option<Uuid>) -> Outcome {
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
            FileCommand::Rename => {
                if !self.visible_panels().0 {
                    self.set_sidebar(root, true);
                }
                self.tree.reveal(root, &clicked);
                self.tree.start_rename(root, clicked);
            }
            FileCommand::Duplicate => file_ops::duplicate_all(&self.workspace.core, &self.files_undo, targets),
            FileCommand::Delete => self.confirm_delete(root, targets),
            FileCommand::Close => {
                if let Some(tab) = tab {
                    self.tabs.close(tab);
                    self.show_active(root);
                    return Outcome { title: true, ..Outcome::default() };
                }
            }
            FileCommand::Pin(pin) => self.tree.decorate(root, Decor::Bookmark, &targets, pin.then_some(ON)),
            FileCommand::Undo => {
                self.undo_files();
            }
            FileCommand::Reveal => crate::system::reveal(&clicked),
            FileCommand::CopyPath => {
                crate::clipboard::copy(clicked.to_string_lossy());
            }
            FileCommand::Share => {
                self.commit_note();
                crate::system::share(&clicked);
            }
            FileCommand::SaveAs => self.save_copy(clicked),
            FileCommand::Color | FileCommand::Symbol => {}
        }
        Outcome::default()
    }

    pub(in crate::app) fn save_copy(&mut self, file: PathBuf) {
        self.commit_note();
        self.pick(move || {
            let dest = crate::native_dialog::save_file(&file.file_name()?.to_string_lossy())?;
            crate::disk::wait();
            let written = std::fs::File::open(&file).map_err(|error| error.to_string()).and_then(|from| dest.write(from));
            written.err().map(|error| super::book::Picked::Unsaved(file, format!("{dest}: {error}")))
        });
    }

    pub(super) fn on_file_menu(&mut self, root: &mut RenderRoot, menu: FileMenu, action: &ErasedAction) -> Outcome {
        let layer = menu.layer;
        let shown = root.has_widget(layer);
        let (command, decor) = match action.downcast_ref::<MenuChoice>() {
            Some(&MenuChoice::Item(index)) => (menu.commands.get(index).copied(), None),
            Some(&MenuChoice::Sub(at, index)) => (None, menu.commands.get(at).and_then(|command| command.decor()).map(|decor| (decor, index))),
            Some(MenuChoice::Dismissed) => (None, None),
            other => {
                if let Some(&MenuChoice::Hover(index)) = other.filter(|_| shown) {
                    root.edit_widget(layer, |mut menu| Menu::show_sub(&mut menu.downcast(), index));
                } else if let Some(crate::ui::editor::TextAction::Changed(query)) = action.downcast_ref() {
                    Menu::search(root, layer, query);
                }
                self.popup = Some(Popup::FileMenu(menu));
                return Outcome::default();
            }
        };
        if shown {
            root.remove_layer(layer);
        }
        if let Some(search) = menu.search {
            let field = search.field.id();
            self.popup = Some(Popup::Search(*search));
            if command.is_none_or(|command| matches!(command, FileCommand::CopyLink | FileCommand::Pin(_))) {
                root.focus_on(Some(field));
            } else {
                self.close_lookup(root);
            }
        }
        if let Some((decor, index)) = decor {
            self.tree.decorate(root, decor, &menu.targets, index.checked_sub(1).and_then(|at| decor.names().get(at).copied()));
        }
        command.map_or_else(Outcome::default, |command| self.file_command(root, command, menu.targets, menu.clicked, menu.tab))
    }
}
