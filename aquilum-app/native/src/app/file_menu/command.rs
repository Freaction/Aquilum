use crate::i18n::t;
use crate::ui::file_tree::Decor;
use crate::ui::icons::{self, Icon};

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
    Pin(bool),
    Color,
    Symbol,
    Undo,
    Reveal,
    CopyPath,
    Share,
    SaveAs,
}

pub(in crate::app) const SENDING: [FileCommand; 2] = [FileCommand::Share, FileCommand::SaveAs];

impl FileCommand {
    pub(super) fn menu(folder: bool, vault: bool, tab: bool, pin: Option<bool>, undo: bool) -> Vec<Self> {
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
            commands.extend(pin.map(Self::Pin));
            commands.extend(files.then_some([Self::Color, Self::Symbol]).into_iter().flatten());
            commands.push(Self::Delete);
            commands.extend(tab.then_some(Self::Close));
        }
        commands.extend((undo && files).then_some(Self::Undo));
        commands
    }

    pub(in crate::app) fn embedded(pin: Option<bool>) -> Vec<Self> {
        let own = pin.map(|pin| [Self::OpenTab, Self::CopyLink, Self::Pin(pin)]);
        own.into_iter().flatten().chain(crate::system::DESKTOP.then_some(Self::Reveal)).chain(SENDING).collect()
    }

    pub(super) fn group(self) -> u8 {
        match self {
            Self::NewNote | Self::NewFolder => 0,
            Self::OpenTab | Self::CopyLink => 1,
            Self::Wrap | Self::Dissolve => 2,
            Self::Rename | Self::Duplicate => 3,
            Self::Pin(_) | Self::Color | Self::Symbol | Self::Reveal | Self::CopyPath => 4,
            Self::Delete => 5,
            Self::Close => 6,
            Self::Undo => 7,
            Self::Share | Self::SaveAs => 8,
        }
    }

    pub(super) fn decor(self) -> Option<Decor> {
        match self {
            Self::Color => Some(Decor::Color),
            Self::Symbol => Some(Decor::Icon),
            _ => None,
        }
    }

    pub(in crate::app) fn label(self, note: bool) -> (String, Icon) {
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
            Self::Pin(true) => (t("fileTree.pin"), icons::BOOKMARK),
            Self::Pin(false) => (t("fileTree.unpin"), icons::BOOKMARK_OFF),
            Self::Color => (t("palette.color"), icons::PALETTE),
            Self::Symbol => (t("fileTree.icon"), icons::STAR),
            Self::Undo => (t("fileTree.undo"), icons::UNDO),
            Self::Reveal => (t("editor.revealFile"), icons::FOLDER),
            Self::CopyPath => (t("editor.copyPath"), icons::CLIPBOARD),
            Self::Share if crate::system::DESKTOP => (t("common.copyFile"), icons::CLIPBOARD),
            Self::Share => (t("common.share"), icons::SHARE),
            Self::SaveAs => (t("common.saveAs"), icons::SAVE),
        }
    }
}
