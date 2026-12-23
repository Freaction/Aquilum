use super::super::adaptive::{bounds, resize};
use super::settings_panes::{DETAIL, LIST, back, dialog, opened, press, shown};
use super::*;
use crate::ui::settings::Tab;
use crate::ui::settings::schema::Section;

fn search(h: &mut Harness, query: &str) {
    let field = dialog(h).filter.field.id();
    h.root.focus_on(Some(field));
    h.type_text(query);
    h.settle();
}

fn open(h: &mut Harness, found: &Tab) {
    press(h, found.id);
    for _ in 0..60 {
        h.anim(std::time::Duration::from_millis(16));
        let _ = h.root.redraw();
    }
}

fn tabs(h: &Harness) -> Vec<(Section, Option<String>)> {
    dialog(h).nav.iter().map(|tab| (tab.section, tab.entry.as_ref().map(|(name, _)| name.clone()))).collect()
}

fn tab(h: &Harness, section: Section, name: &str) -> Tab {
    let found = dialog(h).nav.iter().find(|tab| tab.section == section && tab.entry.as_ref().is_some_and(|(entry, _)| entry == name));
    found.unwrap_or_else(|| panic!("нет вкладки {name}: {:?}", tabs(h))).clone()
}

fn marked(h: &Harness) -> Vec<String> {
    let labels = dialog(h).labels.iter().flatten().filter_map(|label| label.get(&h.root));
    labels.flat_map(|label| label.inner().marks().iter().map(|&(start, end)| label.inner().text()[start..end].to_lowercase()).collect::<Vec<_>>()).collect()
}

fn row_top(h: &Harness, name: &str) -> f64 {
    let label = dialog(h).labels.iter().flatten().filter_map(|label| label.get(&h.root)).find(|label| label.inner().text() == name).expect("строка настройки");
    label.ctx().bounding_box().y0 - bounds(h, dialog(h).content.id()).y0
}

#[test]
fn typing_shows_matching_settings_under_their_sections() {
    let mut h = opened(1000.0);
    assert_eq!(tabs(&h).len(), Section::ALL.len(), "без запроса только разделы");
    search(&mut h, "хранить");
    h.snapshot("settings-search-wide.png");
    let found = tabs(&h);
    assert!(found.contains(&(Section::History, None)), "{found:?}");
    assert!(!found.contains(&(Section::Shortcuts, None)), "разделы без совпадений скрыты: {found:?}");
    let parent = bounds(&h, h.nav(Section::History));
    let (_, entry) = found.iter().find(|(section, entry)| *section == Section::History && entry.is_some()).expect("настройка раздела");
    let nested = bounds(&h, tab(&h, Section::History, entry.as_ref().unwrap()).id);
    assert!(nested.x0 > parent.x0 && nested.y0 >= parent.y1 && nested.x1 == parent.x1, "настройка под разделом с отступом: {nested:?} {parent:?}");

    let clear = dialog(&h).filter.clear;
    press(&mut h, clear);
    assert_eq!(tabs(&h).len(), Section::ALL.len(), "крестик возвращает все разделы");
    assert_eq!(h.root.focused_widget(), Some(dialog(&h).filter.field.id()));
}

#[test]
fn a_found_setting_opens_its_section_scrolls_to_it_and_marks_the_match() {
    let mut h = opened(1000.0);
    search(&mut h, "k3");
    let found = tab(&h, Section::Analysis, "k3");
    open(&mut h, &found);
    assert_eq!(h.section(), Some(Section::Analysis));
    let height = bounds(&h, dialog(&h).content.id()).height();
    assert!((0.0..height).contains(&row_top(&h, "k3")), "строка на экране: {}", row_top(&h, "k3"));
    assert_eq!(marked(&h), ["k3"]);
    h.snapshot("settings-search-open.png");

    let clear = dialog(&h).filter.clear;
    press(&mut h, clear);
    assert!(marked(&h).is_empty(), "без запроса подсветки нет");
}

fn flashed(h: &Harness) -> Vec<String> {
    let labels = dialog(h).labels.iter().flatten().filter_map(|label| label.get(&h.root));
    labels.filter(|label| label.inner().flashed()).map(|label| label.inner().text().to_owned()).collect()
}

#[test]
fn the_opened_setting_flashes_whole_and_fades() {
    let mut h = opened(1000.0);
    search(&mut h, "учитывать");
    let found = tab(&h, Section::Analysis, "Сколько слов заметки учитывать");
    open(&mut h, &found);
    h.snapshot("settings-search-flash.png");
    assert_eq!(flashed(&h), ["Сколько слов заметки учитывать", "Для похожих заметок: больше — точнее, но медленнее"]);
    std::thread::sleep(std::time::Duration::from_secs(2));
    crate::ui::timer::fire(&mut h.root, std::time::Instant::now());
    h.anim(std::time::Duration::from_millis(16));
    assert!(flashed(&h).is_empty(), "вспышка гаснет сама");
    assert_eq!(marked(&h), ["учитывать"], "совпадения остаются");
}

#[test]
fn matches_are_marked_in_the_open_section_while_typing() {
    let mut h = opened(1000.0);
    h.open_section(Section::History);
    assert!(marked(&h).is_empty());
    search(&mut h, "хранить");
    assert!(!marked(&h).is_empty() && marked(&h).iter().all(|text| text == "хранить"), "{:?}", marked(&h));
}

#[test]
fn a_phone_opens_a_found_setting_and_returns_to_the_same_results() {
    let mut h = opened(360.0);
    search(&mut h, "k3");
    h.snapshot("settings-search-phone.png");
    let results = tabs(&h);
    let found = tab(&h, Section::Analysis, "k3");
    open(&mut h, &found);
    assert_eq!((h.section(), shown(&h)), (Some(Section::Analysis), DETAIL));
    let height = bounds(&h, dialog(&h).content.id()).height();
    assert!((0.0..height).contains(&row_top(&h, "k3")), "строка на экране: {}", row_top(&h, "k3"));
    h.snapshot("settings-search-phone-open.png");
    back(&mut h);
    assert_eq!((shown(&h), tabs(&h)), (LIST, results), "возврат к тем же результатам");
    back(&mut h);
    assert_eq!((shown(&h), tabs(&h).len()), (LIST, Section::ALL.len()), "«Назад» сначала стирает запрос");
    back(&mut h);
    assert!(h.app.popup.is_none());
}

#[test]
fn keyboard_opens_the_first_result_and_escape_closes() {
    let mut h = opened(1000.0);
    search(&mut h, "k3");
    h.key(Key::Named(NamedKey::Enter), Modifiers::empty());
    h.settle();
    assert_eq!(h.section(), Some(Section::Analysis));
    h.escape();
    assert!(h.app.popup.is_none(), "Esc закрывает настройки");
}

#[test]
fn the_query_survives_a_rebuild_and_nothing_found_is_said() {
    let mut h = opened(1000.0);
    search(&mut h, "k3");
    let before = tabs(&h);
    h.app.rebuild(&mut h.root);
    h.settle();
    assert_eq!(tabs(&h), before);
    h.app.refresh_settings(&mut h.root);
    for width in [360.0, 1000.0] {
        resize(&mut h, width);
        assert_eq!(tabs(&h), before, "ширина {width}");
    }
    search(&mut h, "щщщ");
    assert!(tabs(&h).is_empty());
    h.snapshot("settings-search-empty.png");
}

#[test]
fn every_found_setting_exists_in_its_section() {
    let mut h = opened(1000.0);
    search(&mut h, "а");
    let found: Vec<Tab> = dialog(&h).nav.iter().filter(|tab| tab.entry.is_some()).cloned().collect();
    assert!(found.len() > 50, "{}", found.len());
    for tab in found {
        h.send(tab.id, crate::ui::widgets::Pressed);
        let (name, nth) = tab.entry.as_ref().unwrap();
        let same = dialog(&h).labels.iter().filter(|row| row[0].get(&h.root).is_some_and(|label| label.inner().text() == name)).count();
        assert!(same > *nth, "{:?}: {name} не найдена в разделе", tab.section);
    }
}
