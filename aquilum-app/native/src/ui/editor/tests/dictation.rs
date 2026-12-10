use std::ops::Range;

use masonry::app::RenderRoot;
use masonry::core::WidgetMut;

use super::support::{TAG, click, editor_id, markdown_root, root, text};
use crate::ui::editor::TextEditor;

fn edit(root: &mut RenderRoot, change: impl FnOnce(&mut WidgetMut<'_, TextEditor>)) {
    let id = editor_id(root);
    root.edit_widget(id, |mut widget| change(&mut widget.downcast()));
}

fn place(root: &RenderRoot) -> Option<Range<usize>> {
    root.get_widget_with_tag(TAG).unwrap().inner().dictation_place()
}

const WORD: Range<usize> = "один ".len().."один два".len();

#[test]
fn a_heard_draft_takes_the_place_of_the_selected_text_like_ime_and_silence_keeps_it() {
    let mut root = root("один два три");
    edit(&mut root, |editor| TextEditor::dictate_at(editor, WORD));
    edit(&mut root, |editor| TextEditor::preview_dictation(editor, ""));
    assert_eq!(text(&root), "один два три", "пустой черновик стёр выделенное");
    edit(&mut root, |editor| TextEditor::preview_dictation(editor, "Раз"));
    assert_eq!(text(&root), "один  три");
    assert_eq!(place(&root), Some(WORD.start..WORD.start));
    edit(&mut root, |editor| TextEditor::dictate(editor, "Раз."));
    assert_eq!(text(&root), "один Раз. три");
}

#[test]
fn a_phrase_replaces_the_selected_place_and_the_next_one_goes_after_it() {
    let mut root = root("один два три");
    edit(&mut root, |editor| TextEditor::dictate_at(editor, WORD));
    edit(&mut root, |editor| TextEditor::dictate(editor, "Раз."));
    edit(&mut root, |editor| TextEditor::dictate(editor, " Два."));
    assert_eq!(text(&root), "один Раз. Два. три");
    edit(&mut root, |editor| TextEditor::undo(editor, false));
    edit(&mut root, |editor| TextEditor::undo(editor, false));
    assert_eq!(text(&root), "один  три");
    edit(&mut root, |editor| TextEditor::undo(editor, false));
    assert_eq!(text(&root), "один два три", "отмена не вернула выделенный текст");
}

#[test]
fn text_typed_at_either_edge_of_the_place_stays_outside_it() {
    let mut root = root("один два три");
    edit(&mut root, |editor| TextEditor::dictate_at(editor, WORD));
    edit(&mut root, |editor| TextEditor::apply_external(editor, WORD.end..WORD.end, ")", true));
    edit(&mut root, |editor| TextEditor::apply_external(editor, WORD.start..WORD.start, "(", true));
    assert_eq!(place(&root), Some(WORD.start + 1..WORD.end + 1));
    edit(&mut root, |editor| TextEditor::dictate(editor, "Раз."));
    assert_eq!(text(&root), "один (Раз.) три");
}

#[test]
fn deleting_the_selected_text_leaves_an_empty_place_where_it_was() {
    let mut root = root("один два три");
    edit(&mut root, |editor| TextEditor::dictate_at(editor, WORD));
    edit(&mut root, |editor| TextEditor::apply_external(editor, WORD.start - 1..WORD.end + 1, "", true));
    assert_eq!(place(&root), Some(WORD.start - 1..WORD.start - 1));
    edit(&mut root, |editor| TextEditor::dictate(editor, " Раз. "));
    assert_eq!(text(&root), "один Раз. три");
}

#[test]
fn from_a_table_cell_text_goes_right_after_the_table_and_leaves_it_whole() {
    let table = "| a | b |\n| --- | --- |\n| 1 | 2 |\n";
    let mut root = markdown_root(&format!("{table}\nпосле"));
    click(&mut root, 60.0, 50.0);
    let place = root.get_widget_with_tag(TAG).unwrap().inner().input_place();
    edit(&mut root, |editor| TextEditor::dictate_at(editor, place));
    edit(&mut root, |editor| TextEditor::dictate(editor, "Раз."));
    assert_eq!(text(&root), format!("{table}Раз.\nпосле"));
}

#[test]
fn an_outside_replacement_moves_the_selection_the_dictation_place_and_the_flash_like_an_edit() {
    let (old, new) = ("первая строка\nвторая строка\nтретья", "Сверху\nпервая строка\nвторая строка!\nтретья");
    let at = |text: &str, word: &str| text.find(word).unwrap()..text.find(word).unwrap() + word.len();
    let (word, last) = (at(old, "вторая"), at(old, "третья"));
    let mut root = root(old);
    edit(&mut root, |editor| {
        TextEditor::select_byte_range(editor, word.end, word.start);
        TextEditor::dictate_at(editor, word.clone());
        TextEditor::flash(editor, last.clone());
    });
    edit(&mut root, |editor| TextEditor::reset_text(editor, new));
    let editor = root.get_widget_with_tag(TAG).unwrap();
    assert_eq!(editor.inner().selection(), at(new, "вторая"));
    assert_eq!(editor.inner().dictation_place(), Some(at(new, "вторая")));
    assert_eq!(editor.inner().flashed(), Some(at(new, "третья")));
}
