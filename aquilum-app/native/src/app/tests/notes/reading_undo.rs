use super::*;
use crate::app::note_page::menu::NoteCommand;
use aquilum_core::history::Source;

const READ: &str = "---\ntype: book\npages: 12/80\n---\nЗаметки";

fn typed_then_read(expanded: bool) -> Harness {
    let mut h = Harness::new();
    let note = h.write_note("Книга.md", "---\ntype: book\npages: 0/80\n---\nЗаметки");
    h.app.tree.decorate(&mut h.root, crate::ui::file_tree::Decor::Properties, std::slice::from_ref(&note), expanded.then_some(crate::ui::file_tree::ON));
    h.open(note.clone());
    h.settle();
    h.focus_editor();
    let body = h.app.note_ids.as_ref().unwrap().body;
    body.edit(&mut h.root, |mut editor| {
        let end = editor.widget.rope().byte_len();
        crate::ui::editor::TextEditor::select_byte_range(&mut editor, end, end);
    });
    h.type_text("!");
    h.app.write_fields(&mut h.root, &note, Source::Reading, &[(crate::frontmatter::PAGES, "12/80".into())]);
    h
}

#[test]
fn reading_progress_keeps_the_undo_of_typed_notes() {
    for expanded in [false, true] {
        let mut h = typed_then_read(expanded);
        let mut choose = |command| {
            super::super::wide::choose(&mut h, command);
            h.deliver();
            h.app.text.to_string()
        };
        assert_eq!(choose(NoteCommand::Undo), READ, "отмена убирает набранное, место чтения остаётся (свойства раскрыты: {expanded})");
        assert_eq!(choose(NoteCommand::Redo), format!("{READ}!"));
    }
}
