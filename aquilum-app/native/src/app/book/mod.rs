mod hero;
mod import;

use std::path::Path;

pub(super) use aquilum_core::files::attachments::BOOK_EXTENSIONS;
use aquilum_core::history::Source;
use aquilum_core::search::paths::has_extension;
use aquilum_core::search::wiki::target::ATTACHMENTS;
use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::Rect;

use super::file_menu::{FileCommand, SENDING};
use super::{App, MenuCommand, Outcome};
use crate::cover;
use crate::frontmatter::{self, BOOK_COVER, BOOK_FILE, COVER, PAGE_COVER, PAGE_COVER_POSITION, PAGES, READ_PERCENT};
use crate::i18n::t;
use crate::ui::book::{CoverAction, ThumbAction};
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::Pressed;

pub(super) use import::{Picked, synthetic_pages, synthetic_total};

pub(in crate::app) fn is_book(path: &Path) -> bool {
    has_extension(path, BOOK_EXTENSIONS)
}

pub(in crate::app) fn is_document(path: &Path) -> bool {
    has_extension(path, ATTACHMENTS) && crate::images::file_kind(path).is_none()
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::app) enum BookCommand {
    Upload,
    File(FileCommand),
    Remove,
}

impl BookCommand {
    fn entry(self) -> (String, Icon) {
        match self {
            BookCommand::Upload => (t("book.replaceFile"), icons::UPLOAD),
            BookCommand::File(command) => command.label(false),
            BookCommand::Remove => (t("book.removeFile"), icons::TRASH),
        }
    }

    fn group(self) -> u8 {
        match self {
            BookCommand::Upload => 0,
            BookCommand::File(_) => 1,
            BookCommand::Remove => 2,
        }
    }
}

impl App {
    pub(super) fn set_fields(&mut self, root: &mut RenderRoot, fields: &[(&str, String)]) {
        let Some(path) = self.note.as_ref().map(|n| n.path.clone()) else { return };
        self.write_fields(root, &path, Source::Me, fields);
    }

    pub(super) fn write_fields(&mut self, root: &mut RenderRoot, path: &Path, source: Source, fields: &[(&str, String)]) {
        let change = |text: &dyn aquilum_core::text::content::Content| frontmatter::set(&frontmatter::head(text), fields);
        if !self.change_note(root, path, source, change) {
            return;
        }
        if self.shows(path) {
            self.hero_shown = None;
            self.refresh_hero(root);
        }
    }

    pub(super) fn on_book_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Option<Outcome> {
        let (_, ids) = &self.note_ids.as_ref()?.hero;
        let pressed = action.downcast_ref::<Pressed>().is_some();
        let chosen = ids.actions.iter().find(|(button, _)| *button == id).map(|&(_, chosen)| chosen).filter(|_| pressed);
        let (more, replace_book, cover) = (ids.more, ids.replace_book, ids.cover);
        let thumbnail = ids.thumbnail.map(|t| t.id());
        let book_button = ids.book_button.map(|b| b.id());
        let book_menu = ids.book_menu;
        let trigger = root.get_widget(id).map_or(Rect::ZERO, |w| w.ctx().bounding_box());
        if let Some(chosen) = chosen {
            self.cover_action(root, chosen);
        } else if pressed && Some(id) == more {
            self.open_cover_menu(root, trigger);
        } else if pressed && Some(id) == replace_book {
            self.pick_image(Picked::BookCover);
        } else if pressed && Some(id) == book_button {
            self.book_pressed(root);
        } else if pressed && Some(id) == book_menu {
            self.open_book_menu(root, trigger);
        } else if Some(id) == thumbnail {
            match action.downcast_ref::<ThumbAction>()? {
                ThumbAction::Remove => self.set_fields(root, &[(BOOK_COVER, String::new())]),
                ThumbAction::Paste => self.paste_book_cover(root),
            }
        } else {
            if let Some(cover) = cover
                && cover.get(root).is_some_and(|c| c.inner().repositioning())
            {
                self.toggle_reposition(root);
            }
            return None;
        }
        Some(Outcome::default())
    }

    fn open_book_menu(&mut self, root: &mut RenderRoot, trigger: Rect) {
        let has_file = self.fields().is_some_and(|f| f.text(BOOK_FILE).is_some_and(|s| !s.trim().is_empty()));
        let sending = SENDING.map(BookCommand::File).into_iter().filter(|_| self.book_file().is_some_and(|file| file.is_file()));
        let commands: Vec<BookCommand> = [BookCommand::Upload].into_iter().chain(sending).chain([BookCommand::Remove]).collect();
        let items = commands.into_iter().map(|command| ((command.entry(), command == BookCommand::Remove && !has_file, command.group()), MenuCommand::Book(command)));
        self.show_commands(root, "book.fileActions", trigger, items);
    }

    pub(super) fn book_command(&mut self, root: &mut RenderRoot, command: BookCommand) {
        match command {
            BookCommand::Upload => self.pick_book(root),
            BookCommand::File(command) => {
                if let Some(file) = self.book_file() {
                    self.file_command(root, command, vec![file.clone()], file, None);
                }
            }
            BookCommand::Remove => self.set_fields(root, &[(BOOK_FILE, String::new()), (PAGES, String::new()), (READ_PERCENT, String::new())]),
        }
    }

    pub(in crate::app) fn cover_action(&mut self, root: &mut RenderRoot, action: CoverAction) {
        match action {
            CoverAction::Add | CoverAction::Replace => self.pick_image(Picked::PageCover),
            CoverAction::UploadBook => self.pick_image(Picked::BookCover),
            CoverAction::Random => {
                let current = self.fields().and_then(|f| f.text(PAGE_COVER).map(str::to_owned));
                let next = cover::random_pattern(current.as_deref());
                self.set_fields(root, &[(COVER, "true".into()), (PAGE_COVER, next), (PAGE_COVER_POSITION, String::new())]);
            }
            CoverAction::Reposition => self.toggle_reposition(root),
            CoverAction::Remove => self.set_fields(root, &[(COVER, String::new()), (PAGE_COVER, String::new()), (PAGE_COVER_POSITION, String::new())]),
        }
    }

    fn open_cover_menu(&mut self, root: &mut RenderRoot, trigger: Rect) {
        let Some((_, ids)) = self.note_ids.as_ref().map(|n| &n.hero) else { return };
        let items: Vec<_> = ids.menu.iter().map(|&action| ((action.entry(), false, 0), MenuCommand::Cover(action))).collect();
        self.show_commands(root, "book.coverActions", trigger, items);
    }
}
