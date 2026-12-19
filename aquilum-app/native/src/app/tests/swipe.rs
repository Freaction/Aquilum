use super::adaptive::{at_width, bounds};
use crate::interface::Side;
use crate::ui::keymap::Command;

#[test]
fn swipes_open_and_close_the_panels_one_at_a_time() {
    let mut h = at_width(360.0);
    for (command, expected) in [
        (Command::SlideRight, Some(Side::Sidebar)),
        (Command::SlideRight, Some(Side::Sidebar)),
        (Command::SlideLeft, None),
        (Command::SlideLeft, Some(Side::Panel)),
        (Command::SlideLeft, Some(Side::Panel)),
        (Command::SlideRight, None),
    ] {
        h.app.command(&mut h.root, command);
        h.settle();
        assert_eq!(h.app.interface.screen().drawer, expected, "{command:?}");
    }
}

#[test]
fn a_swipe_does_nothing_on_a_wide_screen() {
    let mut h = at_width(1400.0);
    let before = h.app.visible_panels();
    h.app.command(&mut h.root, Command::SlideRight);
    h.app.command(&mut h.root, Command::SlideLeft);
    assert_eq!(h.app.visible_panels(), before);
}

#[test]
fn a_swipe_does_not_reach_the_panels_under_an_open_window() {
    let mut h = at_width(360.0);
    h.app.open_settings(&mut h.root);
    h.app.command(&mut h.root, Command::SlideRight);
    assert_eq!(h.app.interface.screen().drawer, None, "панель открылась под настройками");
}

#[test]
fn a_wide_table_keeps_the_sideways_gesture_and_plain_text_leaves_it_to_the_panels() {
    let mut h = at_width(360.0);
    let row = |cell: &str| format!("|{}\n", format!(" {cell} |").repeat(20));
    let note = h.write_note("Таблица.md", &format!("Текст.\n\n{}{}{}", row("Длинный заголовок"), row("---"), row("значение")));
    h.open(note);
    h.settle();
    let ids = h.app.note_ids.as_ref().unwrap();
    let body = bounds(&h, ids.body.id());
    let top = |marker: &str| {
        let editor = ids.body.get(&h.root).unwrap();
        body.y0 + editor.inner().top_of(editor.inner().text().find(marker).unwrap()).unwrap() + 10.0
    };
    let (text, table) = (top("Текст"), top("| Длинный"));
    assert!(!h.scroll((180.0, text), 1.0, (12.0, 0.0)), "обычный текст забрал жест панели");
    assert!(h.scroll((180.0, table), 1.0, (12.0, 0.0)), "таблица отдала жест панели");
}
