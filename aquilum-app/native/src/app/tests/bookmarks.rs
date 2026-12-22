use std::path::PathBuf;

use super::tree_filter::bounds;
use super::*;
use crate::app::file_menu::FileCommand::{self, *};
use crate::ui::menu::MenuChoice;
use crate::ui::tokens::size;
use crate::ui::widgets::Pressed;

pub(super) fn start() -> (Harness, PathBuf) {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    std::fs::create_dir_all(vault.join("Проекты/Внутри")).unwrap();
    std::fs::write(vault.join("Проекты/План.md"), "план").unwrap();
    std::fs::write(vault.join("Заметка.md"), "текст").unwrap();
    h.app.tree.reload(&mut h.root);
    h.settle();
    (h, vault)
}

pub(super) fn choose(h: &mut Harness, path: &std::path::Path, command: FileCommand) {
    h.app.open_file_menu(&mut h.root, vec![path.to_path_buf()], path.to_path_buf(), path.is_dir(), masonry::kurbo::Point::new(300.0, 200.0), None);
    let Some(Popup::FileMenu(crate::app::file_menu::FileMenu { layer, .. })) = &h.app.popup else { panic!("меню не открыто") };
    let (layer, item) = (*layer, h.app.menu_item(command));
    assert_ne!(item, usize::MAX, "в меню нет {command:?}");
    h.act(layer, MenuChoice::Item(item));
    crate::disk::wait();
}

pub(super) fn names(h: &Harness) -> Vec<String> {
    h.app.tree.names()
}

pub(super) fn press_mode(h: &mut Harness, index: usize) {
    let button = bounds(h, h.app.tree.mode_ids()[index]).center();
    h.click(button.x, button.y);
    h.settle();
}

#[test]
fn a_note_and_a_folder_are_pinned_from_the_menu_and_seen_behind_the_bookmark_button() {
    let (mut h, vault) = start();
    press_mode(&mut h, 1);
    assert!(names(&h).is_empty());
    choose(&mut h, &vault.join("Проекты"), Pin(true));
    choose(&mut h, &vault.join("Заметка.md"), Pin(true));
    assert_eq!(names(&h), ["Проекты", "Заметка"], "закреплённое не появилось сразу");
    choose(&mut h, &vault.join("Проекты"), Pin(false));
    assert_eq!(names(&h), ["Заметка"]);
    press_mode(&mut h, 0);
    assert_eq!(names(&h), ["Проекты", "a", "Заметка"]);
}

#[test]
fn the_tab_menu_pins_the_note_too() {
    let (mut h, vault) = start();
    let note = vault.join("Заметка.md");
    h.open(note.clone());
    let id = h.app.tabs.active_id();
    h.app.open_file_menu(&mut h.root, vec![note.clone()], note.clone(), false, masonry::kurbo::Point::new(300.0, 60.0), Some(id));
    let Some(Popup::FileMenu(crate::app::file_menu::FileMenu { layer, commands, .. })) = &h.app.popup else { panic!("меню не открыто") };
    assert_eq!(*commands, [Rename, Duplicate, Pin(true), Delete, Close]);
    let layer = *layer;
    h.act(layer, MenuChoice::Item(2));
    press_mode(&mut h, 1);
    assert_eq!(names(&h), ["Заметка"]);
    assert_eq!(h.app.tabs.tabs().len(), 1, "закрепление закрыло или открыло вкладку");
}

#[test]
fn a_note_outside_the_vault_is_not_offered_for_pinning() {
    let (mut h, _vault) = start();
    let away = crate::test_dir::tempdir();
    let note = away.path().join("чужая.md");
    std::fs::write(&note, "").unwrap();
    h.app.open_file_menu(&mut h.root, vec![note.clone()], note, false, masonry::kurbo::Point::new(300.0, 60.0), Some(h.app.tabs.active_id()));
    assert_eq!(h.app.menu_item(Pin(true)), usize::MAX);
}

#[test]
fn pinned_items_survive_a_restart_and_a_rename_of_the_parent_folder() {
    let (mut h, vault) = start();
    choose(&mut h, &vault.join("Проекты/План.md"), Pin(true));
    h.app.rename_file(&mut h.root, vault.join("Проекты"), vault.join("Работа"));
    crate::disk::wait();
    assert!(h.wait_for(|h| names(h).contains(&"Работа".to_owned())));
    let mut h = h.restarted(1.0);
    press_mode(&mut h, 1);
    assert_eq!(names(&h), ["План"]);
    let row = bounds(&h, h.app.tree.row_id("План").unwrap()).center();
    h.click(row.x, row.y);
    h.settle();
    assert_eq!(h.app.note.as_ref().map(|note| note.path.clone()), Some(vault.join("Работа/План.md")));
}

#[test]
fn a_trashed_note_leaves_the_list_and_undo_returns_it() {
    let (mut h, vault) = start();
    let note = vault.join("Заметка.md");
    choose(&mut h, &note, Pin(true));
    press_mode(&mut h, 1);
    crate::file_ops::trash_all(&h.app.workspace.core, Some(&h.app.files_undo), vault, vec![note]);
    assert!(h.wait_for(|h| names(h).is_empty()), "удалённая заметка осталась в списке");
    h.app.undo_files();
    assert!(h.wait_for(|h| names(h) == ["Заметка"]), "после отмены закрепление потеряно");
}

#[test]
fn a_new_note_brings_the_files_back_and_opens_its_name_for_typing() {
    let (mut h, vault) = start();
    choose(&mut h, &vault.join("Заметка.md"), Pin(true));
    press_mode(&mut h, 1);
    let [new_note, ..] = h.app.tree.toolbar_ids().unwrap();
    h.act(new_note, Pressed);
    assert!(names(&h).len() > 1, "новой заметки не видно: {:?}", names(&h));
    assert!(h.app.tree.rename_field().is_some(), "имя новой заметки не открылось для ввода");
}

#[test]
fn a_new_note_in_a_pinned_folder_stays_in_the_pinned_list() {
    let (mut h, vault) = start();
    choose(&mut h, &vault.join("Проекты"), Pin(true));
    press_mode(&mut h, 1);
    choose(&mut h, &vault.join("Проекты"), NewNote);
    assert_eq!(names(&h), ["Проекты", "Внутри", "Без названия", "План"]);
}

#[test]
fn the_same_note_shown_twice_gets_one_name_field() {
    let (mut h, vault) = start();
    choose(&mut h, &vault.join("Проекты"), Pin(true));
    choose(&mut h, &vault.join("Проекты/План.md"), Pin(true));
    press_mode(&mut h, 1);
    let folder = bounds(&h, h.app.tree.row_id("Проекты").unwrap()).center();
    h.click(folder.x, folder.y);
    assert_eq!(names(&h), ["Проекты", "Внутри", "План", "План"]);
    choose(&mut h, &vault.join("Проекты/План.md"), Rename);
    let field = h.app.tree.rename_field().unwrap().id();
    h.act(field, crate::ui::editor::TextAction::Entered("Смета".into()));
    crate::disk::wait();
    assert!(h.wait_for(|_| vault.join("Проекты/Смета.md").exists()));
    assert_eq!(names(&h), ["Проекты", "Внутри", "Смета", "Смета"]);
}

#[test]
fn the_header_follows_the_design() {
    let (h, _vault) = start();
    let chrome = h.app.chrome.as_ref().unwrap();
    let (rail, sidebar, toggle) = (bounds(&h, chrome.rail.id()), bounds(&h, chrome.sidebar.id()), bounds(&h, chrome.toggle_sidebar));
    let search = bounds(&h, chrome.search_button);
    let [files, bookmarks] = h.app.tree.mode_ids()[..] else { panic!("в шапке не две кнопки") };
    let (files, bookmarks) = (bounds(&h, files), bounds(&h, bookmarks));
    assert_eq!((files.x0 - sidebar.x0, bookmarks.x0 - files.x1), (size::SPACE_8, size::SPACE_6));
    assert_eq!((files.y0, files.height(), files.width()), (toggle.y0, toggle.height(), toggle.width()));
    for button in [toggle, search] {
        assert_eq!((button.x0 - rail.x0, button.width()), (size::SPACE_4, size::BUTTON_S_HEIGHT), "линия сжала кнопку полосы");
    }
}

#[test]
fn a_line_separates_the_sidebar_button_from_the_header_buttons() {
    let (mut h, _vault) = start();
    let chrome = h.app.chrome.as_ref().unwrap();
    let (rail, toggle) = (bounds(&h, chrome.rail.id()), bounds(&h, chrome.toggle_sidebar));
    let pixels = h.frame(W as u16, H as u16, 1.0).frame_pixels().to_vec();
    let at = |x: f64, y: f64| pixels[y as usize * W as usize + x as usize];
    for y in [1.0, toggle.center().y, 38.0, 60.0, 300.0] {
        assert_ne!(at(rail.x1 - 1.0, y), at(rail.x1 - 2.0, y), "линии нет на высоте {y}");
    }
}
