use super::adaptive::{at_width, bounds, hidden, resize};
use super::*;
use crate::ui::widgets::Facts;

fn facts(h: &Harness) -> masonry::core::WidgetId {
    h.app.chrome.as_ref().unwrap().facts.id()
}

fn shown(h: &Harness) -> String {
    h.app.chrome.as_ref().unwrap().facts.get(&h.root).unwrap().inner().text.clone()
}

fn opened(width: f64, text: &str) -> Harness {
    let mut h = at_width(width);
    let note = h.write_note("Счёт.md", text);
    h.open(note);
    assert!(h.wait_for(|h| !shown(h).is_empty()), "счёт не появился");
    h.settle();
    h
}

fn switch(h: &mut Harness, on: bool) {
    let mut config = h.config();
    config.ui.note_stats = on;
    h.app.workspace.core.settings.update_config(config).unwrap();
    h.app.refresh_stats(&mut h.root);
}

#[test]
fn a_note_shows_its_words_and_characters_in_the_bottom_left_corner_without_its_properties() {
    let mut h = opened(f64::from(W), "---\ntags: [раз, два]\n---\nТри простых слова");
    assert_eq!(shown(&h), "3 слова   17 симв.");
    let (pill, canvas) = (bounds(&h, facts(&h)), bounds(&h, h.app.note_ids.as_ref().unwrap().scroll.id()));
    assert_eq!((pill.x0 - canvas.x0, canvas.y1 - pill.y1, pill.height()), (Facts::INSET, Facts::INSET, Facts::HEIGHT), "{pill:?} в {canvas:?}");
    let body = h.app.note_ids.as_ref().unwrap().body.id();
    h.root.focus_on(None);
    h.click(pill.center().x, pill.center().y);
    assert_eq!(h.root.focused_widget(), Some(body), "клик по счёту попадает в текст");
}

#[test]
fn typing_updates_the_count_and_another_note_brings_its_own() {
    let mut h = opened(f64::from(W), "раз");
    h.focus_editor();
    h.type_text("два ");
    assert!(h.wait_for(|h| shown(h) == "2 слова   7 симв."), "{}", shown(&h));
    let other = h.write_note("Другая.md", &"слово ".repeat(2_500));
    h.open(other);
    assert!(h.wait_for(|h| shown(h) == "2\u{a0}500 слов   15\u{a0}000 симв."), "{}", shown(&h));
}

#[test]
fn the_count_goes_away_with_the_setting_and_outside_of_notes_and_an_old_count_never_returns() {
    let mut h = opened(f64::from(W), "раз два");
    h.app.refresh_stats(&mut h.root);
    switch(&mut h, false);
    assert!(!h.wait_for(|h| !shown(h).is_empty()), "выключенный счёт вернулся");
    switch(&mut h, true);
    assert!(h.wait_for(|h| !shown(h).is_empty()));
    h.app.open_graph(&mut h.root);
    assert_eq!(shown(&h), "", "в графе у заметки счёта нет, там своя сводка");
}

#[test]
fn on_a_phone_the_count_gives_its_place_to_the_running_dictation() {
    if !aquilum_core::speech::supported() { return; }
    let mut h = opened(360.0, "раз два");
    let capsule = |h: &Harness| h.app.chrome.as_ref().unwrap().dictation.get(&h.root).unwrap().children()[0].id();
    assert!(!hidden(&h, facts(&h)), "рядом с кнопкой диктовки счёт виден");
    assert!(bounds(&h, facts(&h)).x1 < bounds(&h, capsule(&h)).x0);
    let note = h.app.note.as_ref().unwrap().path.clone();
    super::dictation_away::start(&mut h, note);
    h.settle();
    let fits = bounds(&h, facts(&h)).x1 < bounds(&h, capsule(&h)).x0;
    assert!(hidden(&h, facts(&h)) || fits, "счёт залез под капсулу");
    resize(&mut h, 280.0);
    assert!(hidden(&h, facts(&h)), "в узком окне счёт уступает место");
}
