use super::*;
use crate::ui::editor::slash::{self, ALL};

fn shown(h: &mut Harness) -> bool {
    h.step();
    h.app.suggest_layer.is_some()
}

fn pick(h: &mut Harness, index: usize) {
    assert!(shown(h), "меню команд не открылось: {:?}", h.body_text());
    tap_suggestion(h, index);
}

fn clear(h: &mut Harness) {
    h.app.note_ids.as_ref().unwrap().body.edit(&mut h.root, |mut body| crate::ui::editor::TextEditor::select_everything(&mut body));
    h.key(Key::Named(NamedKey::Backspace), Modifiers::empty());
    assert_eq!(h.body_text(), "");
}

fn typed_inside(command: &slash::Slash) -> String {
    let (mut text, caret) = command.text();
    text.insert(caret, 'x');
    text
}

#[test]
fn every_command_replaces_the_slash_and_typing_continues_inside_it() {
    let mut h = editing("", &[]);
    let names = slash::matching("", true);
    for command in ALL {
        let early = typed_inside(command);
        h.type_text("/");
        pick(&mut h, names.iter().position(|name| *name == command.name()).unwrap());
        assert!(!shown(&mut h), "{}: меню не закрылось", command.name());
        h.type_text("x");
        let body = h.body_text();
        assert!(body == early || body == typed_inside(command), "{}: {body:?}", command.name());
        clear(&mut h);
    }
}

#[test]
fn a_slash_after_text_offers_only_dates_and_inserts_into_the_line() {
    let mut h = editing("", &[]);
    let (date, _) = slash::named(&slash::matching("", false)[0]).unwrap().text();
    h.type_text("Выгрузка /");
    pick(&mut h, 0);
    assert_eq!(h.body_text(), format!("Выгрузка {date}"));
    clear(&mut h);
    h.type_text("текст");
    h.key(Key::Named(NamedKey::Home), Modifiers::empty());
    h.type_text("/");
    pick(&mut h, 0);
    assert_eq!(h.body_text(), format!("{date}текст"), "перед текстом строки — только дата");
}

#[test]
fn a_slash_inside_words_code_links_tables_metadata_or_doubled_opens_nothing() {
    for typed in ["a/", "//", "http://", "`код /", "[[a /"] {
        let mut h = editing("", &[]);
        h.type_text(typed);
        assert!(!shown(&mut h), "{typed:?}");
        assert!(h.body_text().starts_with(typed), "{typed:?}: {:?}", h.body_text());
    }
    for (text, moves) in [("```\n\n```", &[NamedKey::ArrowDown][..]), ("---\ntags: \n---\nтекст", &[NamedKey::ArrowDown, NamedKey::End]), ("| a | b |\n|---|---|\n| c | d |\n", &[])] {
        let mut h = editing(text, moves);
        h.type_text("/");
        assert!(!shown(&mut h), "{text:?}");
        assert!(h.body_text().contains('/'), "{text:?}: {:?}", h.body_text());
    }
}

#[test]
fn the_title_field_never_offers_commands() {
    let mut h = editing("", &[]);
    let title = h.app.note_ids.as_ref().unwrap().title;
    title.focus_all(&mut h.root);
    h.type_text("/");
    assert!(!shown(&mut h));
}

#[test]
fn space_and_escape_close_the_menu_and_keep_what_was_typed() {
    let mut h = editing("", &[]);
    let query: String = ALL[0].name().chars().take(2).collect();
    h.type_text(&format!("/{query}"));
    assert!(shown(&mut h), "{query}");
    h.type_text(" ");
    assert!(!shown(&mut h));
    assert_eq!(h.body_text(), format!("/{query} "));
    clear(&mut h);
    h.type_text("/");
    assert!(shown(&mut h));
    h.escape();
    assert!(!shown(&mut h));
    assert_eq!(h.body_text(), "/");
}

#[test]
fn a_query_still_being_composed_on_the_phone_filters_and_a_tap_replaces_it_whole() {
    let mut h = editing("", &[]);
    let command = &ALL[4];
    let query: String = command.name().chars().take(3).collect();
    assert_eq!(slash::matching(&query, true), [command.name()], "запрос должен оставить одну команду");
    h.type_text("/");
    compose(&mut h, &query);
    pick(&mut h, 0);
    assert_eq!(h.body_text(), command.text().0);
}

#[test]
fn one_undo_brings_back_the_typed_slash() {
    let mut h = editing("", &[]);
    h.type_text("/");
    pick(&mut h, 0);
    assert_ne!(h.body_text(), "/");
    super::super::wide::choose(&mut h, crate::app::note_page::menu::NoteCommand::Undo);
    assert_eq!(h.body_text(), "/");
}
