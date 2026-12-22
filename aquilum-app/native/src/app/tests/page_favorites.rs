use super::bookmarks::{names, press_mode, start};
use super::*;
use crate::app::file_menu::FileCommand::*;
use crate::ui::menu::MenuChoice;

fn page_menu_pin(h: &mut Harness) -> Option<(masonry::core::WidgetId, usize)> {
    h.app.open_page_menu(&mut h.root, masonry::kurbo::Rect::new(10.0, 10.0, 42.0, 42.0));
    let Some(Popup::Menu { layer, commands }) = &h.app.popup else { panic!("меню страницы не открыто") };
    let (layer, at) = (*layer, commands.iter().position(|command| matches!(command, crate::app::MenuCommand::Note(crate::app::note_page::menu::NoteCommand::File(Pin(_))))));
    at.map(|at| (layer, at))
}

#[test]
fn the_page_menu_adds_and_removes_a_note_and_a_picture() {
    let (mut h, vault) = start();
    std::fs::write(vault.join("Фото.png"), "png").unwrap();
    press_mode(&mut h, 1);
    for (file, name) in [("Заметка.md", "Заметка"), ("Фото.png", "Фото.png")] {
        h.open(vault.join(file));
        h.settle();
        for (add, listed) in [(true, vec![name.to_owned()]), (false, Vec::new())] {
            assert_eq!(h.app.pin_offer(&vault.join(file)), Some(add), "{file}");
            let (layer, at) = page_menu_pin(&mut h).expect("в меню страницы нет избранного");
            h.act(layer, MenuChoice::Item(at));
            h.settle();
            assert_eq!(names(&h), listed, "{file}: {add}");
        }
    }
}

#[test]
fn the_page_menu_of_a_note_outside_the_vault_has_no_favorites() {
    let (mut h, _vault) = start();
    let away = crate::test_dir::tempdir();
    let note = away.path().join("чужая.md");
    std::fs::write(&note, "").unwrap();
    h.open(note);
    h.settle();
    assert!(page_menu_pin(&mut h).is_none());
}
