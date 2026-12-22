use super::workspaces::{choose, menu_layer, open_dialog, places, remember, rename_field, row, rows, state};
use super::*;
use crate::app::book::Picked;
use crate::app::workspaces::manage::Command;
use crate::ui::dialog::DialogAnswer;
use crate::ui::editor::TextAction;
use crate::ui::file_tree::Decor;
use crate::ui::scroll::Scrolled;
use aquilum_core::search::paths::same_path;

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn scrolling_keeps_the_renaming_and_a_click_commits_it() {
    let (places, vaults) = places(&["Первая", "Вторая"]);
    let mut h = Harness::with(Some(&vaults[0]), 1.0);
    remember(&h, &vaults[1]);
    open_dialog(&mut h);
    choose(&mut h, &vaults[1], Command::Rename);
    let field = rename_field(&h).unwrap();
    h.type_text("Третья");
    let layer = state(&h).dialog.layer;
    h.act(layer, Scrolled(10.0));
    assert_eq!(rename_field(&h), Some(field), "прокрутка подтвердила имя");

    h.act(layer, DialogAnswer::Cancel);
    assert!(matches!(h.app.popup, Some(Popup::Workspaces(_))), "клик мимо поля должен только подтвердить имя");
    assert!(rename_field(&h).is_none());
    assert_eq!(names(places.path()), ["Первая", "Третья"]);
}

#[test]
fn only_the_letter_case_of_a_vault_can_change() {
    let (places, vaults) = places(&["Первая", "Вторая"]);
    let mut h = Harness::with(Some(&vaults[0]), 1.0);
    remember(&h, &vaults[1]);
    open_dialog(&mut h);
    choose(&mut h, &vaults[1], Command::Rename);
    h.act(rename_field(&h).unwrap(), TextAction::Entered("вторая".into()));
    assert_eq!(state(&h).error.as_deref(), None);
    assert_eq!(names(places.path()), ["Первая", "вторая"]);
}

#[test]
fn a_vault_made_in_the_background_does_not_close_other_windows() {
    let (places, vaults) = places(&["Первая"]);
    let mut h = Harness::with(Some(&vaults[0]), 1.0);
    h.app.open_settings(&mut h.root);
    let made = crate::file_ops::create_folder(places.path(), "База знаний", 1).unwrap();
    h.app.picked_tx.send(Picked::NewVault(Ok(made.clone()))).unwrap();
    h.step();
    assert!(matches!(h.app.popup, Some(Popup::Settings { .. })), "настройки закрылись");
    assert!(h.app.workspace.core.ui_state.workspace(&made).is_some(), "новая база не запомнена");
}

#[test]
fn deleting_a_vault_that_holds_the_open_one_moves_outside_it() {
    let (_places, vaults) = places(&["Внешняя", "Третья"]);
    let inner = vaults[0].join("Внутренняя");
    std::fs::create_dir(&inner).unwrap();
    let mut h = Harness::with(Some(&inner), 1.0);
    remember(&h, &vaults[0]);
    remember(&h, &vaults[1]);
    open_dialog(&mut h);
    choose(&mut h, &vaults[0], Command::Delete);
    let (confirm, _) = state(&h).cancel();
    h.act(confirm, DialogAnswer::Confirm);
    crate::disk::wait();
    assert!(!vaults[0].exists());
    assert!(same_path(h.app.tree.root().unwrap(), &vaults[1]));
}

fn furnish(h: &mut Harness, vault: &std::path::Path) -> std::path::PathBuf {
    let folder = vault.join("Папка");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("внутри.md"), "").unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&folder));
    h.app.tree.decorate(&mut h.root, Decor::Icon, std::slice::from_ref(&folder), Some("star"));
    h.open(folder.join("внутри.md"));
    h.open(vault.join("a.md"));
    folder
}

#[test]
fn renaming_a_vault_carries_its_icons_and_history_and_leaves_nothing_under_the_old_name() {
    let (places, vaults) = places(&["Старая"]);
    let mut h = Harness::with(Some(&vaults[0]), 1.0);
    furnish(&mut h, &vaults[0]);
    open_dialog(&mut h);
    choose(&mut h, &vaults[0], Command::Rename);
    h.act(rename_field(&h).unwrap(), TextAction::Entered("Новая".into()));

    assert_eq!(state(&h).error, None);
    assert_eq!(h.app.tree.decor(Decor::Icon, &h.app.tree.root().unwrap().join("Папка")), Some("star"));
    assert!(h.app.navigation.can_back(), "история переходов потерялась");
    crate::disk::wait();
    let names: Vec<_> = std::fs::read_dir(places.path()).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(names, ["Новая"], "под прежним именем что-то осталось");
}

#[test]
fn a_forgotten_vault_keeps_its_state_in_its_folder_and_a_deleted_one_leaves_nothing() {
    for (command, left) in [(Command::Forget, true), (Command::Delete, false)] {
        let (_places, vaults) = places(&["Первая", "Вторая"]);
        let mut h = Harness::with(Some(&vaults[0]), 1.0);
        furnish(&mut h, &vaults[0]);
        remember(&h, &vaults[1]);
        open_dialog(&mut h);
        choose(&mut h, &vaults[0], command);
        if command == Command::Delete {
            let (confirm, _) = state(&h).cancel();
            h.act(confirm, DialogAnswer::Confirm);
        }
        crate::disk::wait();
        assert_eq!(vaults[0].join(".aquilum/state.json").exists(), left, "{command:?}");
        assert_eq!(vaults[0].exists(), left, "{command:?}: папка удалённой базы появилась снова");
        if left {
            h.app.load_vault(&mut h.root, Some(vaults[0].clone()));
            assert_eq!(h.app.tree.decor(Decor::Icon, &vaults[0].join("Папка")), Some("star"));
        }
    }
}

#[test]
fn forgetting_the_open_vault_keeps_its_folder_and_moves_to_another() {
    let (_places, vaults) = places(&["Первая", "Вторая"]);
    let mut h = Harness::with(Some(&vaults[0]), 1.0);
    remember(&h, &vaults[1]);
    open_dialog(&mut h);
    choose(&mut h, &vaults[0], Command::Forget);
    assert!(vaults[0].join("a.md").is_file(), "файлы базы удалены");
    assert!(h.app.workspace.core.ui_state.workspace(&vaults[0]).is_none(), "база осталась в списке");
    assert_eq!(rows(&h).len(), 1);
    assert!(same_path(h.app.tree.root().unwrap(), &vaults[1]));
}

#[test]
fn a_vault_opens_its_menu_while_another_one_is_being_renamed() {
    let (places, vaults) = places(&["Первая", "Вторая"]);
    let mut h = Harness::with(Some(&vaults[0]), 1.0);
    remember(&h, &vaults[1]);
    open_dialog(&mut h);
    choose(&mut h, &vaults[1], Command::Rename);
    h.settle();
    h.type_text("Третья");
    let at = h.root.get_widget(row(&h, &vaults[0])).unwrap().ctx().bounding_box().center();
    h.press(pointer_at(at.x, at.y, 1.0), PointerButton::Secondary, MOUSE);
    assert!(menu_layer(&h).is_some(), "щелчок ушёл на сохранение имени базы");
    assert!(places.path().join("Третья").is_dir(), "набранное имя базы потеряно");
}
