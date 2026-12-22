use super::menu::{caret_at, choose, menu, press};
use super::*;
use crate::app::editor_requests::EditorCommand::{self, *};
use crate::ui::editor::{TextAction, TextEditor};
use crate::ui::settings::Binding;

pub(super) const TEXT: &str = "Приввет, мир\n\n`приввет` [[Приввет]] #приввет [мир](приввет) $приввет$ ![[приввет.png]]\n\n> [!приввет] мир\n\n```\nприввет\n```\n\nещё приввет\n";

pub(super) fn opened(text: &str) -> Harness {
    let mut h = Harness::new();
    let folder = aquilum_core::spelling::folder(h.vault.path());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("ru.dic"), "3\nпривет\nмир\nещё\n").unwrap();
    std::fs::write(folder.join("ru.aff"), "SET UTF-8\n").unwrap();
    h.open(h.write_note("Проверка.md", text));
    h.focus_editor();
    checked(&mut h);
    h
}

pub(super) fn checked(h: &mut Harness) {
    let _ = h.root.redraw();
    assert!(h.wait_for(|h| !h.app.spelling.busy()));
    let _ = h.root.redraw();
}

pub(super) fn wrong_at(h: &mut Harness, offset: usize) -> Option<String> {
    caret_at(h, offset);
    checked(h);
    let editor = h.app.note_ids.as_ref().unwrap().body.get(&h.root).unwrap();
    editor.inner().misspelled().map(|(_, word)| word)
}

fn right_click(h: &mut Harness, offset: usize) -> Vec<EditorCommand> {
    let at = caret_at(h, offset).center();
    press(h, at, PointerButton::Secondary, 1);
    menu(h).expect("правый щелчок не открыл меню").1
}

fn fixes(h: &mut Harness, offset: usize) -> Vec<EditorCommand> {
    right_click(h, offset);
    assert!(h.wait_for(|h| menu(h).is_some_and(|(_, commands)| matches!(commands[0], Fix(_)))), "замены потерялись");
    menu(h).unwrap().1
}

pub(super) fn waves(h: &mut Harness) -> usize {
    let body = h.app.note_ids.as_ref().unwrap().body.get(&h.root).unwrap().ctx().bounding_box();
    let frame = h.frame(W as u16, H as u16, 1.0);
    let red = |pixel: u32| channel(pixel, 16) > channel(pixel, 8) + 60 && channel(pixel, 16) > channel(pixel, 0) + 60;
    let row = |at: usize| (body.y0..body.y1).contains(&((at / W as usize) as f64)) && (body.x0..body.x1).contains(&((at % W as usize) as f64));
    frame.frame_pixels().iter().enumerate().filter(|&(at, &pixel)| row(at) && red(pixel)).count()
}

pub(super) fn words(h: &Harness) -> Vec<String> {
    h.app.spelling.words()
}

#[test]
fn only_prose_is_checked() {
    let mut h = opened(TEXT);
    let expected = [true, false, false, false, false, false, false, false, false, true];
    let lower = TEXT.to_lowercase();
    let places: Vec<usize> = lower.match_indices("приввет").map(|(at, _)| at).collect();
    let wrong: Vec<bool> = places.iter().map(|&at| wrong_at(&mut h, at + 4).is_some()).collect();
    assert_eq!(wrong, expected);
    assert_eq!(wrong_at(&mut h, TEXT.find("мир").unwrap() + 2), None);
}

#[test]
fn the_word_menu_replaces_and_one_undo_brings_the_word_back() {
    let mut h = opened(TEXT);
    let commands = fixes(&mut h, 4);
    assert_eq!(commands[..3], [Fix("Привет".into()), Learn("Приввет".into()), Paste]);
    choose(&mut h, 0);
    assert!(h.body_text().starts_with("Привет, мир\n"));
    checked(&mut h);
    assert_eq!(right_click(&mut h, 4)[0], Paste, "исправленное слово больше не ошибка");
    h.escape();
    h.key(Key::Character("z".into()), crate::test_dir::command());
    assert_eq!(h.body_text(), TEXT, "замена отменяется одним шагом");
}

#[test]
fn fixes_that_come_late_join_the_menu_that_is_already_open() {
    let mut h = opened(TEXT);
    let spelling = std::sync::Arc::clone(&h.app.spelling);
    let held = spelling.hold();
    assert_eq!(right_click(&mut h, 4)[..2], [Learn("Приввет".into()), Paste], "меню ждёт замены дольше положенного");
    let at = |h: &Harness| h.root.get_widget(h.app.editor_menu.as_ref().unwrap().0).unwrap().ctx().bounding_box().origin();
    let before = at(&h);
    drop(held);
    assert!(h.wait_for(|h| menu(h).is_some_and(|(_, commands)| commands[0] == Fix("Привет".into()))), "замены потерялись");
    let _ = h.root.redraw();
    assert_eq!(at(&h), before, "меню сдвинулось");
    choose(&mut h, 0);
    assert!(h.body_text().starts_with("Привет, мир\n"));
}

#[test]
fn fixes_for_a_closed_menu_do_not_open_it_again() {
    let mut h = opened(TEXT);
    let spelling = std::sync::Arc::clone(&h.app.spelling);
    let held = spelling.hold();
    right_click(&mut h, 4);
    h.escape();
    drop(held);
    checked(&mut h);
    assert!(menu(&h).is_none());
    assert_eq!(fixes(&mut h, 4)[0], Fix("Привет".into()));
}

#[test]
fn a_fix_finds_the_word_again_when_the_text_moved_under_the_menu() {
    let mut h = opened(TEXT);
    right_click(&mut h, 4);
    let body = h.app.note_ids.as_ref().unwrap().body;
    body.edit(&mut h.root, |mut editor| TextEditor::apply_external(&mut editor, 0..0, "Новая строка\n\n", false));
    choose(&mut h, 0);
    assert!(h.body_text().contains("\n\nПривет, мир\n") || h.body_text().contains("\n\nПриввет, мир\n"), "замена попала не в то слово: {}", h.body_text());
    assert!(h.body_text().starts_with("Новая строка\n"));
}

#[test]
fn a_learned_word_loses_its_wave_everywhere_in_the_very_next_frame() {
    let text = "мир\n\nПриввет, приввет и ПРИВВЕТ-мир, мирр\n\n> приввет\n\n- приввет\n\n| приввет | мир |\n| --- | --- |\n| приввет | мир |\n";
    let mut h = opened(text);
    let marked = waves(&mut h);
    let commands = right_click(&mut h, text.find("Приввет").unwrap() + 4);
    assert!(marked > 0 && commands.contains(&Learn("Приввет".into())));
    choose(&mut h, commands.iter().position(|command| matches!(command, Learn(_))).unwrap());
    let left = waves(&mut h);
    assert!(left > 0 && left < marked / 3, "в кадре сразу после добавления осталось {left} из {marked} точек волны, ждали одно слово мирр");
    assert_eq!(words(&h), ["Приввет"]);
    checked(&mut h);
    assert_eq!(waves(&mut h), left, "после перепроверки волна вернулась");
    crate::disk::wait();
    h.app.look_up_dictionaries();
    assert!(h.wait_for(|h| !h.app.dictionaries.0.is_empty()));
    checked(&mut h);
    assert_eq!(waves(&mut h), left);

    h.app.open_settings(&mut h.root);
    h.open_section(Section::Spelling);
    let field = h.binding("поле своих слов", |b| matches!(b, Binding::Text { .. }));
    h.send(field, TextAction::Entered(String::new()));
    assert_eq!(words(&h), [""; 0]);
    h.escape();
    h.settle();
    assert_eq!(h.section(), None);
    assert_eq!(waves(&mut h), marked, "убранное из списка слово снова подчёркнуто");
}

#[test]
fn a_word_learned_while_it_is_still_being_checked_never_gets_a_wave() {
    let mut h = opened("мир\n");
    h.replace_body("приввет мир\n");
    let _ = h.root.redraw();
    let root = h.vault.path().to_path_buf();
    h.app.spelling.learn(&root, Vec::new(), vec!["приввет".into()]);
    checked(&mut h);
    assert_eq!(waves(&mut h), 0);
}
