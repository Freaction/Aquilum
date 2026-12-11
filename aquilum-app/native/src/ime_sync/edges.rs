use super::protocol::{Key, Run, SEEDS, each_order};

fn erased(text: &str, keys: &[Key], expected: &str) {
    for (seed, run) in each_order(text, keys, |_, _| {}) {
        assert_eq!(run.app.text(), expected, "порядок {seed}");
    }
}

#[test]
fn the_keyboard_starts_with_the_note_and_needs_no_report() {
    let mut run = Run::new("заметка", 1);
    assert!(!run.frame(), "приложение заново отправило текст, который клавиатура уже получила при старте");
}

#[test]
fn a_held_delete_key_erases_the_whole_note() {
    erased("раз два три", &[Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete, Key::Delete], "");
}

#[test]
fn a_held_delete_through_words_the_keyboard_composes_erases_everything() {
    let keys = [
        Key::Compose("д"), Key::Compose("дв"), Key::Compose("два"),
        Key::Compose("дв"), Key::Compose("д"), Key::Commit(""), Key::Delete,
        Key::Recompose, Key::Compose("ра"), Key::Compose("р"), Key::Commit(""), Key::Delete,
    ];
    erased("раз ", &keys, "");
}

#[test]
fn the_delete_key_inside_a_composed_word_shortens_it() {
    erased("текст ", &[Key::Compose("слово"), Key::Delete, Key::Delete, Key::Finish], "текст сло");
    erased("текст ", &[Key::Compose("слово"), Key::Delete, Key::Compose("сло"), Key::Commit("слон")], "текст слон");
}

#[test]
fn delete_keys_respect_the_selection_the_edges_and_whole_characters() {
    erased("abcd", &[Key::Select(1, 3), Key::Delete], "ad");
    erased("abcd", &[Key::Select(0, 0), Key::Delete], "abcd");
    erased("abcd", &[Key::Select(1, 1), Key::ForwardDelete], "acd");
    erased("abcd", &[Key::ForwardDelete], "abcd");
    erased("a😀", &[Key::Delete], "a");
    erased("abcd", &[Key::Select(1, 3), Key::Backspace], "bcd");
}

#[test]
fn a_typed_key_lands_where_the_caret_is() {
    erased("", &[Key::Compose("слово"), Key::Type('1')], "слово1");
    erased("abcd", &[Key::Select(0, 3), Key::Type('x')], "xd");
    erased("ab", &[Key::Select(1, 1), Key::Type('ё'), Key::Delete, Key::Type('е')], "aеb");
}

#[test]
fn a_tap_during_a_word_keeps_it_once_and_lets_the_keyboard_finish_it() {
    for seed in 1..=SEEDS {
        let mut run = Run::new("текст ", seed);
        run.play(&[Key::Compose("слово")], |_| {});
        run.play(&[Key::Tap(0)], |_| {});
        run.play(&[Key::React], |_| {});
        assert_eq!(run.app.text(), "текст слово", "порядок {seed}");
        assert_eq!(run.app.state().cursor, 0, "порядок {seed}");
        assert_eq!(run.keyboard.field.compose, None, "порядок {seed}");
    }
}

#[test]
fn a_keyboard_that_keeps_composing_after_a_tap_never_doubles_letters() {
    let keys = [Key::Compose("слов"), Key::Tap(2), Key::Compose("слово"), Key::React, Key::Finish];
    for (seed, run) in each_order("текст ", &keys, |_, _| {}) {
        assert_eq!(run.app.text().replacen("слово", "", 1), "текст ", "порядок {seed}: {}", run.app.text());
    }
    erased("проверки", &[Key::Tap(2), Key::Recompose, Key::Commit("проверки")], "проверки");
    erased("проверки", &[Key::Tap(2), Key::Recompose, Key::Compose("пароверки"), Key::Finish], "пароверки");
}

#[test]
fn a_touch_that_leaves_the_caret_alone_changes_nothing_for_the_keyboard() {
    for seed in 1..=SEEDS {
        let mut run = Run::new("текст ", seed);
        run.play(&[Key::Compose("слово")], |_| {});
        let end = run.app.text().len() + "слово".len();
        run.play(&[Key::Tap(end)], |_| {});
        assert!(run.keyboard.field.compose.is_some(), "порядок {seed}: касание оборвало набор слова");
        run.play(&[Key::Compose("слова"), Key::Commit("слова ")], |_| {});
        assert_eq!(run.app.text(), "текст слова ", "порядок {seed}");
    }
}

#[test]
fn a_held_backspace_through_the_connection_erases_emoji_and_words() {
    erased("a 😀б", &[Key::Backspace, Key::Backspace, Key::Backspace, Key::Backspace, Key::Backspace], "");
    erased("слово ", &[Key::Recompose, Key::Backspace, Key::Recompose, Key::Backspace, Key::Finish], "слов");
}

#[test]
fn enter_while_composing_commits_the_word_and_continues_the_list() {
    erased("- a", &[Key::Compose("бв"), Key::Commit("бв\n")], "- aбв\n- ");
}

#[test]
fn a_shifted_window_is_one_report_and_never_an_edit() {
    let mut run = Run::new("текст", 1);
    let shown = run.session.report(40, run.app.state()).map(|(_, state)| state);
    assert_eq!(shown, Some(run.app.state().to_ime()));
    assert!(run.session.take().is_empty());
    run.session.received(super::Message { session: 1, seq: 1, echo: true, base: Some(40), state: run.app.state().to_ime() });
    assert!(run.session.take().is_empty());
    assert!(run.session.report(40, run.app.state()).is_none(), "окно подтверждено, повторять не нужно");
}
