use super::menu::caret_at;
use super::spelling::{TEXT, checked, opened, waves, words, wrong_at};
use super::*;
use crate::ui::settings::Binding;
use crate::ui::settings::controls::Changed;
use crate::ui::settings::schema::{Action, Setter, Value};

#[test]
fn a_word_from_another_device_is_picked_up_without_a_restart() {
    let mut h = opened("мир\n\nприввет\n");
    assert!(waves(&mut h) > 0);
    let file = aquilum_core::spelling::folder(h.vault.path()).join("phone.json");
    std::fs::write(&file, r#"{"приввет": {"known": true, "saved": 5}}"#).unwrap();
    h.app.workspace.core.emit(aquilum_core::CoreEvent::WorkspaceChanged(vec![file.to_string_lossy().into_owned()]));
    assert!(h.wait_for(|h| words(h) == ["приввет"]));
    checked(&mut h);
    assert_eq!(waves(&mut h), 0);
}

#[test]
fn a_language_added_while_the_window_was_away_works_without_a_restart() {
    let mut h = opened("мир, helllo hello\n");
    assert_eq!(waves(&mut h), 0, "английского словаря ещё нет");
    std::fs::write(aquilum_core::spelling::folder(h.vault.path()).join("en.dic"), "1\nhello\n").unwrap();
    h.app.window_focused();
    assert!(h.wait_for(|h| h.app.dictionaries.0.len() == 2));
    checked(&mut h);
    assert!(waves(&mut h) > 0, "новый язык не заметили");
}

#[test]
fn the_interface_language_does_not_touch_the_dictionaries() {
    let mut h = opened(TEXT);
    for language in ["en", "ru"] {
        let effect = h.app.apply(Setter::Config(|c, v| if let Value::Text(language) = v { c.ui.language.clone_from(language) }), Value::Text(language.into()));
        h.app.finish(&mut h.root, effect);
        assert!(wrong_at(&mut h, 4).is_some(), "{language}: словарь перестал работать");
    }
}

#[test]
fn a_dictionary_is_switched_off_and_removed_in_its_row() {
    let mut h = opened(TEXT);
    h.app.open_settings(&mut h.root);
    h.open_section(Section::Spelling);
    assert!(h.wait_for(|h| h.app.dictionaries.0.len() == 1));
    let toggle = |h: &mut Harness, on: bool| {
        let switch = h.binding("выключатель словаря", |b| matches!(b, Binding::Switch(Setter::Dictionary(0))));
        h.send(switch, Changed::Bool(on));
    };
    toggle(&mut h, false);
    checked(&mut h);
    assert!(h.wait_for(|h| h.app.dictionaries.0.first().is_some_and(|one| !one.on)));
    let gone = |h: &mut Harness| h.wait_for(|h| h.app.note_ids.as_ref().unwrap().body.get(&h.root).unwrap().inner().misspelled().is_none());
    caret_at(&mut h, 4);
    assert!(gone(&mut h), "выключенный словарь подчёркивает");
    toggle(&mut h, true);
    assert!(h.wait_for(|h| h.app.note_ids.as_ref().unwrap().body.get(&h.root).unwrap().inner().misspelled().is_some()));

    let more = h.binding("меню словаря", |b| matches!(b, Binding::Button(Action::Menu(items)) if items.iter().any(|item| item.action == Action::RemoveDictionary("ru".into()))));
    h.send(more, crate::ui::widgets::Pressed);
    assert!(h.menu_open(), "три точки не открыли меню");
    h.choose(0);
    assert!(h.wait_for(|h| h.app.dictionaries.0.is_empty()));
    assert!(gone(&mut h), "без словаря ошибок нет");
    assert!(!aquilum_core::spelling::folder(h.vault.path()).join("ru.dic").exists());
}

#[test]
fn a_dictionary_that_did_not_load_says_so() {
    let mut h = opened(TEXT);
    h.app.open_settings(&mut h.root);
    h.open_section(Section::Spelling);
    let (root, bad) = (h.vault.path().to_path_buf(), h.write_note("битый.oxt", "не архив"));
    h.app.respell(move |spelling| Some(spelling.import(&root, &bad)));
    assert!(h.wait_for(|h| h.app.dictionaries.1.as_ref().is_some_and(|failed| failed.contains("битый.oxt"))));
    assert_eq!(h.app.dictionaries.0.len(), 1, "прежние словари остались");
}

#[test]
fn a_switched_off_check_marks_nothing() {
    let mut h = opened("Приввет, мир\n");
    assert!(wrong_at(&mut h, 4).is_some());
    let effect = h.app.apply(Setter::Config(|c, _| c.spelling.check = false), Value::Bool(false));
    h.app.finish(&mut h.root, effect);
    assert_eq!(waves(&mut h), 0);
    assert_eq!(wrong_at(&mut h, 4), None);
}
