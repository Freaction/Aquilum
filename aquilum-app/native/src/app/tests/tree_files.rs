use super::*;
use crate::i18n::t;
use crate::ui::dialog::DialogAnswer;
use crate::ui::menu::MenuChoice;

#[test]
fn a_picture_in_the_tree_has_a_menu_and_goes_to_the_trash_as_a_file() {
    let mut h = Harness::new();
    let picture = h.vault.path().join("картинка.png");
    std::fs::write(&picture, [0u8; 8]).unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&picture));
    let _ = h.root.redraw();
    let row = h.app.tree.row_id("картинка.png").expect("строки картинки нет");
    let at = h.root.get_widget(row).unwrap().ctx().bounding_box().center();
    h.press(pointer_at(at.x, at.y, 1.0), PointerButton::Secondary, MOUSE);
    let Some(Popup::FileMenu(crate::app::file_menu::FileMenu { layer, .. })) = &h.app.popup else { panic!("у картинки нет меню") };
    let layer = *layer;
    let delete = h.app.menu_item(crate::app::file_menu::FileCommand::Delete);
    h.act(layer, MenuChoice::Item(delete));
    let Some(Popup::Confirm(dialog, _)) = &h.app.popup else { panic!("удаление не спросило подтверждения") };
    let dialog = dialog.layer;
    let shown = texts(h.root.get_widget(dialog).unwrap());
    assert!(shown.contains(&t("confirm.fileTitle")) && shown.iter().any(|text| text.contains("картинка.png")), "{shown:?}");
    h.act(dialog, DialogAnswer::Confirm);
    assert!(h.wait_for(|_| !picture.exists()), "картинка не ушла в корзину");
}

#[test]
fn the_delete_key_asks_about_the_files_selected_in_the_tree() {
    use crate::ui::keymap::{self, Command, Scope};
    let delete = Key::Named(NamedKey::Delete);
    assert_eq!(keymap::command(&[Scope::Files], &delete, Modifiers::empty()), Some(Command::DeleteFiles));
    assert_eq!(keymap::command(&[Scope::Global], &delete, Modifiers::empty()), None, "Delete в тексте должен стирать символ");
    let mut h = Harness::new();
    let picture = h.vault.path().join("картинка.png");
    std::fs::write(&picture, [0u8; 8]).unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&picture));
    let _ = h.root.redraw();
    assert!(h.app.command(&mut h.root, Command::DeleteFiles).is_none(), "без выделения Delete ничего не удаляет");
    let row = h.app.tree.row_id("картинка.png").expect("строки картинки нет");
    let at = h.root.get_widget(row).unwrap().ctx().bounding_box().center();
    h.click_with(at.x, at.y, crate::test_dir::command());
    assert_eq!(h.app.tree.selection(), [picture.clone()]);
    assert!(h.app.command(&mut h.root, Command::DeleteFiles).is_some());
    assert!(matches!(h.app.popup, Some(Popup::Confirm(..))), "Delete не спросил подтверждения");
    h.escape();
    assert!(picture.exists(), "отмена удалила файл");
}

#[test]
fn a_cancelled_or_abandoned_tree_drag_leaves_no_ghost() {
    let mut h = Harness::new();
    let at = h.root.get_widget(h.app.tree.row_id("a").unwrap()).unwrap().ctx().bounding_box().center();
    let pressed = |x: f64, y: f64| {
        let mut state = pointer_at(x, y, 1.0);
        state.buttons.insert(PointerButton::Primary);
        state
    };
    for end in [PointerEvent::Cancel(MOUSE), PointerEvent::Down(PointerButtonEvent { pointer: MOUSE, ..primary(pressed(at.x, at.y)) })] {
        h.root.handle_pointer_event(moved(MOUSE, pointer_at(at.x, at.y, 1.0)));
        h.root.handle_pointer_event(PointerEvent::Down(PointerButtonEvent { pointer: MOUSE, ..primary(pressed(at.x, at.y)) }));
        h.root.handle_pointer_event(moved(MOUSE, pressed(at.x, at.y + 40.0)));
        h.deliver();
        assert!(h.app.tree.dragging());
        if matches!(end, PointerEvent::Cancel(_)) {
            h.root.handle_pointer_event(end);
        } else {
            h.app.pointer_event(&mut h.root, end);
        }
        h.deliver();
        assert!(!h.app.tree.dragging(), "плашка перетаскивания осталась");
        h.root.handle_pointer_event(PointerEvent::Cancel(MOUSE));
        h.deliver();
    }
}
