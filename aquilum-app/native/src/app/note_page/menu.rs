use masonry::app::RenderRoot;
use masonry::kurbo::Rect;

use super::super::file_menu::FileCommand;
use super::super::{App, MenuCommand, Outcome, Popup};
use crate::i18n::t;
use crate::ui::book::CoverAction;
use crate::ui::editor::TextEditor;
use crate::ui::icons;
use crate::ui::menu::{Entry, Menu};

#[derive(Clone, Copy, PartialEq)]
pub(in crate::app) enum NoteCommand {
    Undo,
    Redo,
    Wide,
    Reading,
    BookNote,
    ExportPdf,
    Reveal,
    CopyPath,
    File(FileCommand),
    Close,
}

const PIN: NoteCommand = NoteCommand::File(FileCommand::Pin(true));

const NOTE_COMMANDS: [NoteCommand; 10] = [
    NoteCommand::Undo,
    NoteCommand::Redo,
    NoteCommand::Wide,
    NoteCommand::ExportPdf,
    NoteCommand::Reveal,
    NoteCommand::CopyPath,
    NoteCommand::File(FileCommand::Duplicate),
    PIN,
    NoteCommand::File(FileCommand::Delete),
    NoteCommand::Close,
];

const BOOK_COMMANDS: [NoteCommand; 6] = [NoteCommand::BookNote, NoteCommand::Wide, NoteCommand::Reading, NoteCommand::Reveal, NoteCommand::CopyPath, PIN];

const FILE_COMMANDS: [NoteCommand; 3] = [NoteCommand::Reveal, NoteCommand::CopyPath, PIN];

fn group(command: MenuCommand) -> u8 {
    match command {
        MenuCommand::Note(NoteCommand::Undo | NoteCommand::Redo) => 1,
        MenuCommand::Note(NoteCommand::BookNote) => 2,
        MenuCommand::Note(_) => 3,
        _ => 0,
    }
}

impl NoteCommand {
    fn offered(self, compact: bool, pin: Option<bool>) -> Option<Self> {
        match self {
            NoteCommand::Wide => (!compact).then_some(self),
            NoteCommand::Reveal => crate::system::DESKTOP.then_some(self),
            PIN => pin.map(|pin| NoteCommand::File(FileCommand::Pin(pin))),
            _ => Some(self),
        }
    }

    fn entry(self, wide: bool, noted: bool) -> (String, icons::Icon) {
        match self {
            NoteCommand::Undo => (t("settings.shortcuts.undo"), icons::UNDO),
            NoteCommand::Redo => (t("settings.shortcuts.redo"), icons::REDO),
            NoteCommand::Wide => (t(if wide { "editor.normalWidth" } else { "editor.wideMode" }), icons::MOVE_HORIZONTAL),
            NoteCommand::Reading => (t("reader.settings"), icons::SETTINGS_2),
            NoteCommand::BookNote => (t(if noted { "reader.openNote" } else { "reader.createNote" }), icons::FILE_TEXT),
            NoteCommand::ExportPdf => (t("editor.exportPdf"), icons::FILE_TEXT),
            NoteCommand::Reveal => (t("editor.revealFile"), icons::FOLDER),
            NoteCommand::CopyPath => (t("editor.copyPath"), icons::CLIPBOARD),
            NoteCommand::File(command) => command.label(true),
            NoteCommand::Close => (t("editor.closeNote"), icons::X),
        }
    }
}

impl App {
    fn page_path(&self) -> Option<std::path::PathBuf> {
        self.note.as_ref().map(|note| note.path.clone()).or_else(|| self.tabs.active().file().map(std::path::Path::to_path_buf))
    }

    pub(in crate::app) fn open_page_menu(&mut self, root: &mut RenderRoot, trigger: Rect) {
        let (compact, wide, noted) = (self.compact(), self.interface.wide(), self.reader_has_note());
        let pin = self.page_path().and_then(|path| self.pin_offer(&path));
        let (list, title): (&[NoteCommand], _) = match (&self.note_ids, &self.reader) {
            (Some(_), _) => (&NOTE_COMMANDS, "editor.noteActions"),
            (None, Some(_)) => (&BOOK_COMMANDS, "reader.actions"),
            (None, None) => (&FILE_COMMANDS, "fileTree.fileActions"),
        };
        let fields = self.note_ids.as_ref().map(|_| self.fields().unwrap_or_default()).filter(|fields| !fields.has_page_cover());
        let covers = fields.map_or_else(Vec::new, |fields| CoverAction::list(None, compact && fields.is_book()));
        let body = self.note_ids.as_ref().and_then(|ids| ids.body.get(root));
        let can = |redo: bool| body.as_ref().is_some_and(|editor| editor.inner().can_undo(redo));
        let notes = list.iter().filter_map(|command| command.offered(compact, pin)).map(|command| {
            let disabled = match command {
                NoteCommand::Undo => !can(false),
                NoteCommand::Redo => !can(true),
                _ => false,
            };
            (MenuCommand::Note(command), command.entry(wide, noted), disabled)
        });
        let items: Vec<(MenuCommand, (String, icons::Icon), bool)> = covers.into_iter().map(|action| (MenuCommand::Cover(action), action.entry(), false)).chain(notes).collect();
        let divided = |index: usize| index > 0 && group(items[index - 1].0) != group(items[index].0);
        let entries: Vec<Entry<'_>> = items.iter().enumerate().map(|(index, (_, (label, icon), disabled))| Entry { label, icon: Some(*icon), disabled: *disabled, divided: divided(index) }).collect();
        let menu = Menu::entries(&t(title), &entries);
        let commands = items.iter().map(|&(command, ..)| command).collect();
        self.show_menu(root, menu, trigger, |layer| Popup::Menu { layer, commands });
    }

    pub(in crate::app) fn note_command(&mut self, root: &mut RenderRoot, command: NoteCommand) -> Outcome {
        match (command, self.page_path()) {
            (NoteCommand::Undo | NoteCommand::Redo, _) => {
                if let Some(ids) = &self.note_ids {
                    ids.body.edit(root, |mut body| TextEditor::undo(&mut body, command == NoteCommand::Redo));
                }
            }
            (NoteCommand::Wide, _) => self.toggle_wide_mode(root),
            (NoteCommand::Reading, _) => self.show_settings(root, crate::ui::settings::schema::Section::Reader),
            (NoteCommand::BookNote, _) => return self.open_book_note(root),
            (NoteCommand::ExportPdf, _) => self.export_pdf(root),
            (NoteCommand::Reveal, Some(path)) => crate::system::reveal(&path),
            (NoteCommand::CopyPath, Some(path)) => {
                crate::clipboard::copy(path.to_string_lossy());
            }
            (NoteCommand::File(command), Some(path)) => return self.file_command(root, command, vec![path.clone()], path, None),
            (NoteCommand::Close, _) => return self.close_active_tab(root),
            _ => {}
        }
        Outcome::default()
    }
}
