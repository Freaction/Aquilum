use super::*;

#[derive(Clone, Copy, Debug)]
enum Step {
    Text(&'static str),
    Key(NamedKey),
    Shift(NamedKey),
    Command(&'static str),
}

fn play(root: &mut RenderRoot, steps: &[Step]) {
    for step in steps {
        match *step {
            Step::Text(text) => typing(root, text),
            Step::Key(key) => named(root, key),
            Step::Shift(key) => press(root, Key::Named(key), Modifiers::SHIFT),
            Step::Command(key) => command_key(root, key),
        }
    }
}

fn played(steps: &[Step], cell: bool) -> RenderRoot {
    let (mut root, _) = entered("", cell);
    play(&mut root, steps);
    root
}

#[test]
fn a_cell_types_lists_breaks_and_marks_exactly_like_a_note() {
    use NamedKey::{Backspace, Enter, Tab};
    use Step::{Command, Key, Shift, Text};
    let scenarios: &[&[Step]] = &[
        &[Text("- раз"), Key(Enter), Text("два")],
        &[Text("1. раз"), Key(Enter), Text("два"), Key(Enter), Text("три")],
        &[Text("- [ ] задача"), Key(Enter), Text("ещё")],
        &[Text("- раз"), Key(Enter), Key(Tab), Text("вложенный"), Key(Enter), Shift(Tab), Text("обратно")],
        &[Text("- раз"), Key(Enter), Key(Enter), Text("после списка")],
        &[Text("строка"), Shift(Enter), Text("перенос")],
        &[Text("первый"), Key(Enter), Key(Enter), Text("второй абзац")],
        &[Text("слово"), Command("a"), Command("b")],
        &[Text("раз"), Key(Backspace), Key(Backspace), Text("ы")],
        &[Text("> цитата"), Key(Enter), Text("дальше")],
        &[Text("раз два"), Command("z")],
        &[Text("**жирный** и `код`"), Key(NamedKey::ArrowLeft), Key(NamedKey::ArrowLeft), Shift(NamedKey::Home)],
    ];
    for steps in scenarios {
        let (note, cell) = (played(steps, false), played(steps, true));
        let expected = focus(&note);
        assert_eq!(focus(&cell), expected, "{steps:?}");
        assert_eq!(cell_value(&cell), expected.0.trim_end(), "{steps:?}: в файл записано не то");
        assert!(text(&cell).ends_with(TAIL), "{steps:?}: {}", text(&cell));
    }
}

#[test]
fn undo_and_redo_walk_a_cell_through_the_same_states_as_a_note() {
    use NamedKey::{Backspace, Enter, Tab};
    use Step::Text;
    let steps = [Text("- раз"), Step::Key(Enter), Text("два три"), Step::Key(Backspace), Step::Key(Enter), Step::Key(Tab), Text("четыре")];
    let (mut note, mut cell) = (played(&steps, false), played(&steps, true));
    let mut states = vec![focus(&note)];
    for _ in 0..20 {
        assert_eq!(focus(&cell), focus(&note), "отмена №{}", states.len());
        assert_eq!(cell_value(&cell), focus(&note).0.trim_end());
        if focus(&note).0.is_empty() {
            break;
        }
        command_key(&mut note, "z");
        command_key(&mut cell, "z");
        states.push(focus(&note));
    }
    assert_eq!(focus(&note).0, "", "отмена не дошла до начала");
    for state in states.iter().rev().skip(1) {
        command_key(&mut note, "y");
        command_key(&mut cell, "y");
        assert_eq!(&focus(&note), state);
        assert_eq!(&focus(&cell), state, "повтор в ячейке разошёлся с заметкой");
    }
}

#[test]
fn undo_after_leaving_a_cell_brings_the_caret_back_into_it() {
    let (mut root, _) = entered("", true);
    typing(&mut root, "раз");
    named(&mut root, NamedKey::Escape);
    typing(&mut root, "!");
    assert!(text(&root).ends_with("!после"), "{}", text(&root));
    command_key(&mut root, "z");
    assert!(!in_cell(&root), "после первой отмены каретка должна остаться в заметке");
    command_key(&mut root, "z");
    assert_eq!(focus(&root), (String::new(), 0, String::new()), "вторая отмена не вернула каретку в ячейку");
    typing(&mut root, "x");
    assert_eq!(cell_value(&root), "x");
    command_key(&mut root, "z");
    command_key(&mut root, "y");
    assert_eq!(focus(&root), ("x".to_owned(), 1, String::new()));
}

#[test]
fn an_outside_edit_while_a_cell_is_open_is_kept_and_typing_stays_in_the_same_cell_and_place() {
    let grid = "| a | b |\n| --- | --- |\n| 1 | 2 |\nпосле";
    let outside = |root: &mut RenderRoot, from: &str, to: &str| {
        let synced = text(root).replacen(from, to, 1);
        let id = editor_id(root);
        root.edit_widget(id, move |mut w| TextEditor::reset_text(&mut w.downcast(), &synced));
        let _ = root.redraw();
    };
    let cases: [(&str, &str, &str); 5] = [
        ("| b |", "| bb |", "| xa | bb |\n| --- | --- |\n| 1 | 2 |\nпосле"),
        ("| a |", "| aaa |", "| xaaa | b |\n| --- | --- |\n| 1 | 2 |\nпосле"),
        ("| --- | --- |\n", "| --- | --- |\n| n | m |\n", "| xa | b |\n| --- | --- |\n| n | m |\n| 1 | 2 |\nпосле"),
        ("после", "после!", "| xa | b |\n| --- | --- |\n| 1 | 2 |\nпосле!"),
        ("| a | b |\n", "Сверху\n\n| a | b |\n", "Сверху\n\n| xa | b |\n| --- | --- |\n| 1 | 2 |\nпосле"),
    ];
    for (from, to, expected) in cases {
        let (mut root, _) = bench(grid);
        click(&mut root, 60.0, 55.0);
        named(&mut root, NamedKey::Home);
        assert_eq!(focus(&root), ("a".to_owned(), 0, String::new()));
        outside(&mut root, from, to);
        typing(&mut root, "x");
        assert_eq!(text(&root), expected, "правка {from:?} → {to:?}");
    }
    let (mut root, _) = bench(grid);
    click(&mut root, 60.0, 85.0);
    assert_eq!(focus(&root).0, "1");
    outside(&mut root, "| --- | --- |\n", "| --- | --- |\n| n | m |\n");
    typing(&mut root, "x");
    assert_eq!(text(&root), "| a | b |\n| --- | --- |\n| n | m |\n| 1x | 2 |\nпосле", "набор ушёл в чужую строку");
}
