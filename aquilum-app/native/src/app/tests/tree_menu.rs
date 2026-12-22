use super::*;
use crate::app::file_menu::FileCommand::{self, *};
use crate::ui::menu::MenuChoice;
use masonry::kurbo::Point;
use std::path::PathBuf;

fn choose(h: &mut Harness, targets: Vec<PathBuf>, clicked: PathBuf, folder: bool, command: FileCommand) {
    h.app.open_file_menu(&mut h.root, targets, clicked, folder, Point::new(300.0, 200.0), None);
    let Some(Popup::FileMenu(crate::app::file_menu::FileMenu { layer, .. })) = &h.app.popup else { panic!("меню не открыто") };
    let (layer, item) = (*layer, h.app.menu_item(command));
    h.act(layer, MenuChoice::Item(item));
    crate::disk::wait();
}

fn undo(h: &mut Harness) {
    assert!(h.app.command(&mut h.root, crate::ui::keymap::Command::UndoFiles).is_some(), "отменять нечего");
    crate::disk::wait();
}

fn commands(h: &Harness) -> Vec<FileCommand> {
    let Some(Popup::FileMenu(crate::app::file_menu::FileMenu { commands, .. })) = &h.app.popup else { panic!("меню не открыто") };
    commands.clone()
}

#[test]
fn each_place_in_the_tree_has_its_own_commands() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    let (folder, note) = (vault.join("Папка"), vault.join("Заметка.md"));
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(&note, "текст").unwrap();
    h.app.tree.paths_changed(&mut h.root, &[folder.clone(), note.clone()]);
    let _ = h.root.redraw();

    let row = h.app.tree.row_id("Заметка").expect("строки заметки нет");
    let below = h.root.get_widget(row).unwrap().ctx().bounding_box();
    h.press(pointer_at(below.center().x, below.y1 + 60.0, 1.0), PointerButton::Secondary, MOUSE);
    assert_eq!(commands(&h), [NewNote, NewFolder], "по пустому месту — только создание");
    h.escape();

    h.app.open_file_menu(&mut h.root, vec![folder.clone()], folder.clone(), true, Point::new(300.0, 200.0), None);
    assert_eq!(commands(&h), [NewNote, NewFolder, Wrap, Dissolve, Rename, Duplicate, Pin(true), Color, Symbol, Delete]);
    h.escape();
    h.app.open_file_menu(&mut h.root, vec![note.clone()], note.clone(), false, Point::new(300.0, 200.0), None);
    assert_eq!(commands(&h), [OpenTab, CopyLink, Wrap, Rename, Duplicate, Pin(true), Color, Symbol, Delete]);
    h.escape();

    choose(&mut h, vec![note.clone()], note.clone(), false, CopyLink);
    assert_eq!(crate::clipboard::text().as_deref(), Some("[[Заметка]]"));
    choose(&mut h, vec![note.clone()], note.clone(), false, OpenTab);
    assert_eq!(h.app.tabs.tabs().len(), 2, "заметка открылась в новой вкладке");
    assert_eq!(h.app.tabs.active().path(), Some(note.as_path()));
}

#[test]
fn notes_go_into_a_new_folder_and_undo_puts_them_back() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    let (first, second) = (vault.join("Первая.md"), vault.join("Вторая.md"));
    std::fs::write(&first, "1").unwrap();
    std::fs::write(&second, "2").unwrap();

    choose(&mut h, vec![first.clone(), second.clone()], first.clone(), false, Wrap);
    let folder = vault.join(crate::file_ops::UNTITLED_NOTE);
    assert!(folder.join("Первая.md").is_file() && folder.join("Вторая.md").is_file() && !first.exists());

    undo(&mut h);
    assert!(first.is_file() && second.is_file() && !folder.exists(), "отмена вернула всё одним шагом");
}

#[test]
fn a_dissolved_folder_comes_back_with_everything_on_undo() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    let folder = vault.join("Папка");
    std::fs::create_dir_all(folder.join("Вложенная")).unwrap();
    std::fs::write(folder.join("Общая.md"), "из папки").unwrap();
    std::fs::write(folder.join("Вложенная/b.md"), "b").unwrap();
    std::fs::write(vault.join("Общая.md"), "в корне").unwrap();

    choose(&mut h, vec![folder.clone()], folder.clone(), true, Dissolve);
    assert!(!folder.exists() && vault.join("Вложенная/b.md").is_file());
    assert_eq!(std::fs::read_to_string(vault.join("Общая (1).md")).unwrap(), "из папки", "совпавшее имя получает номер");

    undo(&mut h);
    assert_eq!(std::fs::read_to_string(folder.join("Общая.md")).unwrap(), "из папки");
    assert!(folder.join("Вложенная/b.md").is_file() && !vault.join("Общая (1).md").exists());
    assert_eq!(std::fs::read_to_string(vault.join("Общая.md")).unwrap(), "в корне");
}

#[test]
fn new_notes_folders_and_deletions_are_undone_too() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    let note = vault.join("Заметка.md");
    std::fs::write(&note, "текст").unwrap();

    choose(&mut h, Vec::new(), vault.clone(), true, NewFolder);
    let folder = vault.join(crate::file_ops::UNTITLED_NOTE);
    assert!(folder.is_dir());
    undo(&mut h);
    assert!(!folder.exists());

    crate::file_ops::trash_all(&h.app.workspace.core, Some(&h.app.files_undo), vault.clone(), vec![note.clone()]);
    crate::disk::wait();
    assert!(!note.exists());
    undo(&mut h);
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "текст", "удалённое вернулось из корзины");
    assert!(h.app.command(&mut h.root, crate::ui::keymap::Command::UndoFiles).is_none(), "журнал пуст — Ctrl+Z не перехватывается");
}

#[test]
fn ctrl_z_undoes_files_only_outside_the_text() {
    use crate::ui::keymap::{self, Command, Scope};
    let z = Key::Character("z".into());
    let action = crate::test_dir::command();
    assert_eq!(keymap::command(&[Scope::Global, Scope::Files], &z, action), Some(Command::UndoFiles));
    assert_eq!(keymap::command(&[Scope::Text], &z, action), Some(Command::Undo));
}
