use std::path::{Path, PathBuf};

use super::*;
use crate::app::file_menu::FileCommand;
use crate::ui::file_tree::Decor;

pub(super) fn start() -> (Harness, PathBuf) {
    let h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    (h, vault)
}

pub(super) fn file(h: &mut Harness, name: &str, color: Option<&'static str>) -> PathBuf {
    let path = h.vault.path().join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    if path.extension().is_some() {
        std::fs::write(&path, "текст").unwrap();
    } else {
        std::fs::create_dir_all(&path).unwrap();
    }
    h.app.tree.reload(&mut h.root);
    if color.is_some() {
        h.app.tree.decorate(&mut h.root, Decor::Color, std::slice::from_ref(&path), color);
    }
    path
}

pub(super) fn color(h: &Harness, path: &Path) -> Option<&'static str> {
    h.app.tree.decor(Decor::Color, path)
}

pub(super) fn rename(h: &mut Harness, from: &Path, to: &Path) {
    h.app.rename_file(&mut h.root, from.to_path_buf(), to.to_path_buf());
    crate::disk::wait();
    h.wait_for(|_| to.exists());
    h.step();
}

pub(super) fn run(h: &mut Harness, targets: Vec<PathBuf>, command: FileCommand) {
    let clicked = targets[0].clone();
    let folder = clicked.is_dir();
    h.app.open_file_menu(&mut h.root, targets, clicked, folder, masonry::kurbo::Point::new(300.0, 200.0), None);
    let Some(Popup::FileMenu(crate::app::file_menu::FileMenu { layer, .. })) = &h.app.popup else { panic!("меню не открыто") };
    let (layer, item) = (*layer, h.app.menu_item(command));
    h.act(layer, crate::ui::menu::MenuChoice::Item(item));
    crate::disk::wait();
}

#[test]
fn a_note_renamed_in_its_title_or_tab_keeps_the_color() {
    let (mut h, vault) = start();
    let note = file(&mut h, "Заметка.md", Some("blue"));
    let to = vault.join("Другая.md");
    rename(&mut h, &note, &to);
    assert_eq!((color(&h, &note), color(&h, &to)), (None, Some("blue")));
}

#[test]
fn undoing_a_rename_returns_the_color() {
    let (mut h, vault) = start();
    let note = file(&mut h, "Заметка.md", Some("blue"));
    rename(&mut h, &note, &vault.join("Другая.md"));
    h.app.undo_files();
    crate::disk::wait();
    assert!(h.wait_for(|h| color(h, &note) == Some("blue")), "после отмены цвет потерян");
}

#[test]
fn a_rename_from_the_core_moves_the_marks_of_a_folder_and_everything_inside() {
    let (mut h, vault) = start();
    let folder = file(&mut h, "Проекты", Some("green"));
    let inner = file(&mut h, "Проекты/Внутри", Some("red"));
    let picture = file(&mut h, "Проекты/Внутри/схема.png", Some("blue"));
    let to = vault.join("Работа");
    aquilum_core::files::gate::rename(&h.app.workspace.core, &folder, &to).unwrap();
    assert!(h.wait_for(|h| color(h, &to) == Some("green")), "папка потеряла цвет");
    assert_eq!((color(&h, &to.join("Внутри")), color(&h, &to.join("Внутри/схема.png"))), (Some("red"), Some("blue")));
    assert_eq!((color(&h, &folder), color(&h, &inner), color(&h, &picture)), (None, None, None));
}

#[test]
fn a_picture_renamed_from_the_core_keeps_its_color() {
    let (mut h, vault) = start();
    let picture = file(&mut h, "схема.png", Some("blue"));
    let to = vault.join("план.png");
    aquilum_core::files::gate::rename(&h.app.workspace.core, &picture, &to).unwrap();
    assert!(h.wait_for(|h| color(h, &to) == Some("blue")), "картинка потеряла цвет");
}

#[test]
fn wrapping_and_dissolving_keep_the_marks() {
    let (mut h, vault) = start();
    let note = file(&mut h, "Заметка.md", Some("blue"));
    run(&mut h, vec![note.clone()], FileCommand::Wrap);
    let wrapped = vault.join("Без названия/Заметка.md");
    assert!(h.wait_for(|h| color(h, &wrapped) == Some("blue")), "обёртывание в папку потеряло цвет");
    run(&mut h, vec![vault.join("Без названия")], FileCommand::Dissolve);
    assert!(h.wait_for(|h| color(h, &note) == Some("blue")), "расформирование папки потеряло цвет");
}

#[test]
fn a_note_dropped_beside_its_namesake_does_not_take_over_its_color() {
    let (mut h, vault) = start();
    let note = file(&mut h, "Заметка.md", Some("blue"));
    let namesake = file(&mut h, "Архив/Заметка.md", Some("red"));
    let (from, to) = (tree_rect(&h, "Заметка").center(), tree_rect(&h, "Архив").center());
    h.drag((from.x, from.y), (to.x, to.y));
    crate::disk::wait();
    let landed = vault.join("Архив/Заметка (1).md");
    assert!(h.wait_for(|_| landed.exists()), "заметка не перенеслась");
    h.wait_for(|h| color(h, &landed).is_some());
    assert_eq!((color(&h, &note), color(&h, &namesake), color(&h, &landed)), (None, Some("red"), Some("blue")));
}

fn tree_rect(h: &Harness, name: &str) -> masonry::kurbo::Rect {
    h.root.get_widget(h.app.tree.row_id(name).unwrap_or_else(|| panic!("нет строки {name}"))).unwrap().ctx().bounding_box()
}

#[test]
fn a_failed_rename_puts_the_old_name_back_into_the_tree() {
    let (mut h, vault) = start();
    let note = file(&mut h, "Заметка.md", Some("blue"));
    let to = vault.join("Новое.md");
    h.app.tree.start_rename(&mut h.root, note.clone());
    let field = h.app.tree.rename_field().unwrap().id();
    let (go, held) = std::sync::mpsc::channel::<()>();
    let late = to.clone();
    crate::disk::run(move || {
        let _ = held.recv();
        std::fs::write(late, "чужая").unwrap();
    });
    h.send(field, crate::ui::editor::TextAction::Entered("Новое".into()));
    drop(go);
    crate::disk::wait();
    assert!(h.wait_for(|h| h.app.tree.names().contains(&"Заметка".to_owned())), "прежнее имя не вернулось: {:?}", h.app.tree.names());
    assert_eq!((color(&h, &note), color(&h, &to)), (Some("blue"), None), "цвет ушёл к чужой заметке");
}

#[test]
fn a_note_inside_a_renamed_open_folder_opens_by_its_new_path() {
    let (mut h, vault) = start();
    file(&mut h, "Проекты/План.md", None);
    let folder = tree_rect(&h, "Проекты").center();
    h.click(folder.x, folder.y);
    assert!(h.app.tree.names().contains(&"План".to_owned()));
    rename(&mut h, &vault.join("Проекты"), &vault.join("Работа"));
    assert!(h.app.tree.names().contains(&"План".to_owned()), "раскрытая папка закрылась после переименования: {:?}", h.app.tree.names());
    let row = tree_rect(&h, "План").center();
    h.click(row.x, row.y);
    h.settle();
    assert_eq!(h.app.note.as_ref().map(|note| note.path.clone()), Some(vault.join("Работа/План.md")));
}

#[test]
fn an_open_note_and_its_unfolded_properties_follow_a_renamed_folder() {
    let (mut h, vault) = start();
    let note = file(&mut h, "Проекты/План.md", None);
    h.open(note.clone());
    h.app.tree.decorate(&mut h.root, crate::ui::file_tree::Decor::Properties, std::slice::from_ref(&note), true.then_some(crate::ui::file_tree::ON));
    aquilum_core::files::gate::rename(&h.app.workspace.core, &vault.join("Проекты"), &vault.join("Работа")).unwrap();
    let to = vault.join("Работа").join("План.md");
    assert!(h.wait_for(|h| h.app.note.as_ref().is_some_and(|note| note.path == to)), "открытая заметка осталась на старом пути");
    assert!(h.app.tree.decor(crate::ui::file_tree::Decor::Properties, &to).is_some(), "свойства свернулись после переименования папки");
}

#[cfg(not(target_os = "linux"))]
#[test]
fn marks_survive_a_restart_when_the_new_path_came_in_another_case() {
    let (mut h, vault) = start();
    let note = file(&mut h, "Заметка.md", Some("blue"));
    let to = PathBuf::from(vault.to_string_lossy().to_uppercase()).join("Другая.md");
    aquilum_core::files::gate::rename(&h.app.workspace.core, &note, &to).unwrap();
    assert!(h.wait_for(|h| color(h, &to) == Some("blue")));
    let h = h.restarted(1.0);
    assert_eq!(color(&h, &vault.join("Другая.md")), Some("blue"), "цвет не сохранился на диск");
}
