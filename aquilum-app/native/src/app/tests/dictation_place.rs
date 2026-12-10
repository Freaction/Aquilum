use super::*;
use super::dictation_away::say;
use crate::dictation::Phase;
use crate::ui::editor::TextEditor;

fn select(h: &mut Harness, anchor: usize, caret: usize) {
    let body = h.app.note_ids.as_ref().unwrap().body;
    body.edit(&mut h.root, |mut editor| TextEditor::select_byte_range(&mut editor, anchor, caret));
}

fn start_at(h: &mut Harness, note: std::path::PathBuf, anchor: usize, caret: usize) {
    h.open(note);
    select(h, anchor, caret);
    h.app.dictate_here(&mut h.root);
}

fn phase(h: &mut Harness, phase: Phase) {
    h.app.dictation.hear(phase, Vec::new());
    h.app.on_dictation(&mut h.root);
}

fn outside(h: &mut Harness, note: &std::path::Path, text: &str) {
    h.app.persist();
    std::fs::write(note, text).unwrap();
    h.app.workspace.core.emit(aquilum_core::CoreEvent::WorkspaceRescanned);
    h.app.on_core_events(&mut h.root);
}

const WORD: std::ops::Range<usize> = "один ".len().."один два".len();

#[test]
fn the_first_phrase_replaces_the_text_selected_at_the_start_in_either_direction() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "один два три");
    start_at(&mut h, note.clone(), WORD.end, WORD.start);
    say(&mut h, "Раз.");
    say(&mut h, "Два.");
    assert_eq!(h.body_text(), "один Раз. Два. три");
    phase(&mut h, Phase::Off);
    start_at(&mut h, note, WORD.start, "один Раз.".len());
    say(&mut h, "Три.");
    assert_eq!(h.body_text(), "один Три. Два. три");
}

#[test]
fn a_selection_is_kept_when_nothing_is_heard_and_replaced_even_after_the_caret_moves() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "один два три");
    start_at(&mut h, note.clone(), WORD.start, WORD.end);
    phase(&mut h, Phase::Off);
    assert_eq!(h.body_text(), "один два три", "диктовка без единого слова стёрла выделенное");
    start_at(&mut h, note, WORD.start, WORD.end);
    select(&mut h, 0, 0);
    say(&mut h, "Раз.");
    assert_eq!(h.body_text(), "один Раз. три");
}

#[test]
fn a_selection_of_the_whole_note_is_replaced_by_the_first_phrase() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "один два три");
    start_at(&mut h, note, 0, "один два три".len());
    say(&mut h, "Раз.");
    assert_eq!(h.body_text(), "Раз.");
}

#[test]
fn a_selected_place_survives_an_outside_edit_the_background_and_a_rebuilt_window() {
    let mut h = Harness::new();
    let (a, b) = (h.write_note("a.md", "один два три"), h.write_note("b.md", "другая"));
    start_at(&mut h, a.clone(), WORD.start, WORD.end);
    outside(&mut h, &a, "Ноль один два три!");
    h.app.replace_root(&mut h.root);
    h.settle();
    h.open(b.clone());
    h.open(a.clone());
    h.open(b);
    say(&mut h, "Раз.");
    h.app.persist();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "Ноль один Раз. три!");
}

#[test]
fn the_caret_moved_after_the_start_or_on_pause_does_not_move_where_dictation_writes() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "первая строка\nвторая строка");
    let place = "первая строка".len();
    start_at(&mut h, note, place, place);
    select(&mut h, 0, 0);
    say(&mut h, "Раз.");
    assert_eq!(h.body_text(), "первая строка Раз.\nвторая строка");
    phase(&mut h, Phase::Paused);
    let end = h.body_text().len();
    select(&mut h, end, end);
    phase(&mut h, Phase::Listening);
    say(&mut h, "Два.");
    assert_eq!(h.body_text(), "первая строка Раз. Два.\nвторая строка");
}

#[test]
fn an_outside_edit_above_inside_and_below_keeps_the_place_of_dictation_in_the_open_note() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "начало\n\nконец");
    start_at(&mut h, note.clone(), "начало".len(), "начало".len());
    say(&mut h, "Раз.");
    outside(&mut h, &note, "Сверху.\nНачало Раз.\n\nконец снаружи");
    assert_eq!(h.body_text(), "Сверху.\nНачало Раз.\n\nконец снаружи", "правка снаружи не подтянулась");
    say(&mut h, "Два.");
    assert_eq!(h.body_text(), "Сверху.\nНачало Раз. Два.\n\nконец снаружи");
}

#[test]
fn opening_the_metadata_keeps_the_place_of_dictation() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "---\ntags: a\n---\nпервая\n\nвторая");
    start_at(&mut h, note, "первая".len(), "первая".len());
    say(&mut h, "Раз.");
    assert_eq!(h.body_text(), "первая Раз.\n\nвторая");
    h.act(h.app.note_ids.as_ref().unwrap().metadata.id(), crate::ui::note::MetadataToggled);
    assert_eq!(h.body_text(), "---\ntags: a\n---\nпервая Раз.\n\nвторая", "метаданные не раскрылись");
    say(&mut h, "Два.");
    assert_eq!(h.body_text(), "---\ntags: a\n---\nпервая Раз. Два.\n\nвторая");
}

#[test]
fn a_note_in_the_background_receives_dictation_at_its_place_and_continues_there_on_return() {
    let mut h = Harness::new();
    let (a, b) = (h.write_note("a.md", "первая\n\nвторая"), h.write_note("b.md", "другая"));
    start_at(&mut h, a.clone(), "первая".len(), "первая".len());
    say(&mut h, "Раз.");
    h.open(b);
    say(&mut h, "Два.");
    h.app.persist();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "первая Раз. Два.\n\nвторая", "в фоне фраза ушла в конец заметки");
    h.open(a.clone());
    say(&mut h, "Три.");
    assert_eq!(h.body_text(), "первая Раз. Два. Три.\n\nвторая", "после возврата диктовка пошла не на своё место");
    phase(&mut h, Phase::Off);
    h.app.persist();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "первая Раз. Два. Три.\n\nвторая");
}

#[test]
fn an_outside_edit_of_the_background_note_keeps_the_place_of_dictation() {
    let mut h = Harness::new();
    let (a, b) = (h.write_note("a.md", "первая\n\nвторая"), h.write_note("b.md", "другая"));
    start_at(&mut h, a.clone(), "первая".len(), "первая".len());
    h.open(b);
    say(&mut h, "Раз.");
    h.app.persist();
    std::fs::write(&a, "Сверху.\nПервая Раз.\n\nвторая снаружи").unwrap();
    h.app.reload_away(std::slice::from_ref(&a), false);
    say(&mut h, "Два.");
    phase(&mut h, Phase::Off);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "Сверху.\nПервая Раз. Два.\n\nвторая снаружи");
}

#[test]
fn rebuilding_the_window_keeps_the_place_of_dictation() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "первая\n\nвторая");
    start_at(&mut h, note, "первая".len(), "первая".len());
    say(&mut h, "Раз.");
    h.app.replace_root(&mut h.root);
    h.settle();
    say(&mut h, "Два.");
    assert_eq!(h.body_text(), "первая Раз. Два.\n\nвторая");
}

#[test]
fn a_dictated_phrase_is_counted_once_in_the_unsaved_change_of_the_note() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "текст");
    start_at(&mut h, note.clone(), "текст".len(), "текст".len());
    say(&mut h, "Раз.");
    let saved = std::fs::read_to_string(&note).unwrap().len() as isize;
    let growth = h.app.note.as_ref().unwrap().unsaved_growth();
    assert_eq!(saved + growth, h.app.text.byte_len() as isize, "фраза учтена в несохранённой правке дважды");
}
