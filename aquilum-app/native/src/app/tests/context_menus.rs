use masonry::core::WidgetId;
use masonry::kurbo::Point;

use super::tree_filter::{bounds, field, names, start};
use super::*;
use crate::app::file_menu::FileCommand::{self, *};
use crate::ui::file_tree::Decor;
use crate::ui::menu::MenuChoice;

pub(super) fn right(h: &mut Harness, at: Point) {
    h.press(pointer_at(at.x, at.y, 1.0), PointerButton::Secondary, MOUSE);
    h.settle();
    h.deliver();
}

pub(super) fn right_on(h: &mut Harness, id: WidgetId) {
    let at = bounds(h, id).center();
    right(h, at);
}

pub(super) fn row(h: &Harness, name: &str) -> WidgetId {
    h.app.tree.row_id(name).unwrap_or_else(|| panic!("нет строки {name}: {:?}", names(h)))
}

pub(super) fn target(h: &Harness) -> Option<String> {
    h.app.file_menu().map(|menu| menu.clicked.file_stem().unwrap().to_string_lossy().into_owned())
}

fn pick(h: &mut Harness, command: FileCommand) {
    let (layer, item) = (h.app.file_menu().expect("меню не открыто").layer, h.app.menu_item(command));
    h.act(layer, MenuChoice::Item(item));
    crate::disk::wait();
    h.settle();
}

#[test]
fn a_row_opens_its_menu_while_the_search_field_of_the_tree_is_focused() {
    for query in ["", "коф"] {
        let (_vault, mut h) = start();
        let at = bounds(&h, field(&h)).center();
        h.click(at.x, at.y);
        if !query.is_empty() {
            h.type_text(query);
            assert!(h.wait_for(|h| names(h) == ["Проекты", "Кофемолка", "Кофе"]));
        }
        for _ in 0..2 {
            let id = row(&h, "Кофе");
            right_on(&mut h, id);
            assert_eq!(target(&h).as_deref(), Some("Кофе"), "{query:?}: меню не выпало");
            h.escape();
            assert_eq!(target(&h), None);
            h.click(at.x, at.y);
            assert_eq!(h.root.focused_widget(), Some(field(&h)));
        }
    }
}

#[test]
fn the_menu_of_a_field_gives_way_to_the_menu_of_a_row_and_back() {
    let (_vault, mut h) = start();
    let (field, id) = (field(&h), row(&h, "Кофе"));
    right_on(&mut h, field);
    assert!(h.app.editor_menu.is_some(), "у поля поиска нет своего меню");
    right_on(&mut h, id);
    assert_eq!((target(&h).as_deref(), h.app.editor_menu.is_some()), (Some("Кофе"), false));
    right_on(&mut h, field);
    assert_eq!((target(&h), h.app.editor_menu.is_some()), (None, true));
}

fn searched() -> (tempfile::TempDir, Harness) {
    let (vault, mut h) = start();
    h.wait_indexed(4);
    h.app.open_search(&mut h.root);
    h.type_search("кофе");
    h.wait_results(2);
    h.settle();
    (vault, h)
}

fn search(h: &Harness) -> &crate::app::search::SearchState {
    let Some(Popup::Search(state)) = &h.app.popup else { panic!("окно поиска закрыто") };
    state
}

fn place(h: &Harness, name: &str) -> Point {
    let at = (0..search(h).result_count()).find(|at| search(h).result(*at).ends_with(name)).expect("результата нет");
    bounds(h, search(h).card(at)).center()
}

fn on_result(h: &mut Harness, name: &str) {
    let at = place(h, name);
    right(h, at);
    assert_eq!(target(h).map(|stem| format!("{stem}.md")).as_deref(), Some(name), "по найденной заметке меню не выпало");
}

#[test]
fn a_found_note_opens_its_menu_and_closing_it_returns_to_the_search() {
    let (_vault, mut h) = searched();
    for _ in 0..2 {
        on_result(&mut h, "Кофемолка.md");
        h.escape();
        assert_eq!(h.root.focused_widget(), Some(search(&h).field_id()), "поле поиска потеряло фокус");
        assert_eq!((search(&h).result_count(), target(&h)), (2, None));
    }
    let other = place(&h, "Кофе.md");
    on_result(&mut h, "Кофемолка.md");
    right(&mut h, Point::new(other.x - 40.0, other.y));
    assert_eq!(target(&h).as_deref(), Some("Кофе"), "со второй найденной заметки меню не открылось");
    h.app.back(&mut h.root);
    assert_eq!(search(&h).result_count(), 2, "«Назад» закрыл вместе с меню и поиск");
}

#[test]
fn marks_from_the_menu_of_a_found_note_keep_the_search_open() {
    let (vault, mut h) = searched();
    let note = vault.path().join("Проекты").join("Кофемолка.md");
    on_result(&mut h, "Кофемолка.md");
    pick(&mut h, Pin(true));
    assert!(h.app.tree.decor(Decor::Bookmark, &note).is_some());
    assert_eq!(h.root.focused_widget(), Some(search(&h).field_id()));
    on_result(&mut h, "Кофемолка.md");
    let (layer, color) = (h.app.file_menu().unwrap().layer, h.app.menu_item(Color));
    h.act(layer, MenuChoice::Sub(color, 1));
    assert!(h.app.tree.decor(Decor::Color, &note).is_some());
    assert_eq!(search(&h).result_count(), 2);
}

#[test]
fn answers_that_come_while_the_menu_is_open_are_not_lost() {
    let (vault, mut h) = searched();
    std::fs::write(vault.path().join("Кофейня.md"), "кофе").unwrap();
    on_result(&mut h, "Кофе.md");
    h.app.start_index();
    let found = |h: &Harness| h.app.file_menu().and_then(|menu| menu.search.as_ref()).map(|state| state.result_count());
    assert!(h.wait_for(|h| found(h) == Some(3)), "результаты под меню не обновились: {:?}", found(&h));
    assert_eq!(target(&h).as_deref(), Some("Кофе"), "новые результаты закрыли меню");
    h.escape();
    assert_eq!(search(&h).result_count(), 3);
}

#[test]
fn opening_a_found_note_from_its_menu_closes_the_search() {
    let (vault, mut h) = searched();
    on_result(&mut h, "Кофемолка.md");
    pick(&mut h, OpenTab);
    assert!(h.app.popup.is_none());
    assert_eq!(h.app.tabs.active().path(), Some(vault.path().join("Проекты").join("Кофемолка.md").as_path()));
}

#[test]
fn renaming_a_found_note_shows_its_row_even_in_a_closed_folder_of_a_hidden_sidebar() {
    let (vault, mut h) = searched();
    h.app.set_sidebar(&mut h.root, false);
    on_result(&mut h, "Кофемолка.md");
    pick(&mut h, Rename);
    assert!(h.app.visible_panels().0, "переименование идёт в скрытой панели");
    let field = h.app.tree.rename_field().expect("поля переименования не видно: папка свёрнута").id();
    assert_eq!((h.app.tree.renaming(), h.root.focused_widget()), (Some(vault.path().join("Проекты").join("Кофемолка.md")), Some(field)));
}

#[test]
fn deleting_a_found_note_asks_first() {
    let (_vault, mut h) = searched();
    on_result(&mut h, "Кофе.md");
    pick(&mut h, Delete);
    assert!(matches!(h.app.popup, Some(Popup::Confirm(..))), "удаление не спросило подтверждения");
}
