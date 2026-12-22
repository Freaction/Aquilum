use crate::i18n::t;
use crate::ui::icons;

#[derive(Clone, Debug, PartialEq)]
pub enum EditorCommand {
    Fix(String),
    Learn(String),
    Cut,
    Copy,
    Paste,
    SelectAll,
    UploadImage,
    InsertBook,
    InsertDocument,
    InsertTable,
    InsertFrontmatter,
}

pub(super) const SELECTED: &[EditorCommand] = &[EditorCommand::Cut, EditorCommand::Copy, EditorCommand::Paste, EditorCommand::SelectAll];
pub(super) const CARET: &[EditorCommand] = &[
    EditorCommand::Paste,
    EditorCommand::SelectAll,
    EditorCommand::UploadImage,
    EditorCommand::InsertBook,
    EditorCommand::InsertDocument,
    EditorCommand::InsertTable,
    EditorCommand::InsertFrontmatter,
];
pub(super) const MEDIA: &[EditorCommand] = &[EditorCommand::Paste, EditorCommand::SelectAll, EditorCommand::UploadImage];
pub(super) const PLAIN: &[EditorCommand] = &[EditorCommand::Paste, EditorCommand::SelectAll];

impl EditorCommand {
    pub(super) fn entry(&self) -> (String, icons::Icon) {
        match self {
            EditorCommand::Fix(word) => (word.clone(), icons::SPELL_CHECK),
            EditorCommand::Learn(_) => (t("editor.learnWord"), icons::PLUS),
            EditorCommand::Cut => (t("common.cut"), icons::SCISSORS),
            EditorCommand::Copy => (t("common.copy"), icons::COPY),
            EditorCommand::Paste => (t("common.paste"), icons::CLIPBOARD),
            EditorCommand::SelectAll => (t("common.selectAll"), icons::TEXT_SELECT),
            EditorCommand::UploadImage => (t("editor.uploadImage"), icons::UPLOAD),
            EditorCommand::InsertBook => (t("editor.insertBook"), icons::BOOK_OPEN),
            EditorCommand::InsertDocument => (t("editor.insertDocument"), icons::FILE_TEXT),
            EditorCommand::InsertTable => (t("editor.insertTable"), icons::TABLE),
            EditorCommand::InsertFrontmatter => (t("editor.insertFrontmatter"), icons::TAG),
        }
    }
}
