use masonry::app::RenderRoot;
use masonry::kurbo::Rect;

use super::super::file_menu::FileCommand;
use super::super::{App, MenuCommand, Outcome};
use crate::i18n::t;
use crate::ui::book::CoverAction;
use crate::ui::editor::TextEditor;
use crate::ui::icons;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::app) enum NoteCommand {
    Undo,
    Redo,
    Wide,
    Reading,
    BookNote,
    ExportPdf,
    File(FileCommand),
    Close,
}

const PIN: NoteCommand = NoteCommand::File(FileCommand::Pin(true));
const REVEAL: NoteCommand = NoteCommand::File(FileCommand::Reveal);
const COPY_PATH: NoteCommand = NoteCommand::File(FileCommand::CopyPath);
const SHARE: NoteCommand = NoteCommand::File(FileCommand::Share);
const SAVE_AS: NoteCommand = NoteCommand::File(FileCommand::SaveAs);

const NOTE_COMMANDS: [NoteCommand; 12] = [
    NoteCommand::Undo,
    NoteCommand::Redo,
    NoteCommand::Wide,
    NoteCommand::ExportPdf,
    REVEAL,
    COPY_PATH,
    NoteCommand::File(FileCommand::Duplicate),
    PIN,
    SHARE,
    SAVE_AS,
    NoteCommand::File(FileCommand::Delete),
    NoteCommand::Close,
];

const BOOK_COMMANDS: [NoteCommand; 8] = [NoteCommand::BookNote, NoteCommand::Wide, NoteCommand::Reading, REVEAL, COPY_PATH, PIN, SHARE, SAVE_AS];

const FILE_COMMANDS: [NoteCommand; 5] = [REVEAL, COPY_PATH, PIN, SHARE, SAVE_AS];

impl NoteCommand {
    fn offered(self, compact: bool, pin: Option<bool>) -> Option<Self> {
        match self {
            NoteCommand::Wide => (!compact).then_some(self),
            REVEAL => crate::system::DESKTOP.then_some(self),
            PIN => pin.map(|pin| NoteCommand::File(FileCommand::Pin(pin))),
            _ => Some(self),
        }
    }

    fn group(self) -> u8 {
        match self {
            NoteCommand::Undo | NoteCommand::Redo => 1,
            NoteCommand::BookNote => 2,
            SHARE | SAVE_AS => 4,
            _ => 3,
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
            ((command.entry(wide, noted), disabled, command.group()), MenuCommand::Note(command))
        });
        let items: Vec<_> = covers.into_iter().map(|action| ((action.entry(), false, 0), MenuCommand::Cover(action))).chain(notes).collect();
        self.show_commands(root, title, trigger, items);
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
            (NoteCommand::File(command), Some(path)) => return self.file_command(root, command, vec![path.clone()], path, None),
            (NoteCommand::Close, _) => return self.close_active_tab(root),
            _ => {}
        }
        Outcome::default()
    }
}
