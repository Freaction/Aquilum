use super::context_menus::{right, right_on, row, target};
use super::tree_filter::{bounds, start};
use super::*;

fn renaming(h: &mut Harness, path: std::path::PathBuf, name: &str) {
    h.app.tree.start_rename(&mut h.root, path);
    h.settle();
    let field = h.app.tree.rename_field().unwrap();
    assert_eq!(h.root.focused_widget(), Some(field.id()));
    field.edit(&mut h.root, |mut field| crate::ui::editor::TextEditor::reset_text(&mut field, name));
}

#[test]
fn a_row_opens_its_menu_while_another_one_is_being_renamed() {
    let (vault, mut h) = start();
    renaming(&mut h, vault.path().join("Кофе.md"), "Яблоко");
    let id = row(&h, "Чай");
    right_on(&mut h, id);
    assert_eq!(target(&h).as_deref(), Some("Чай"), "щелчок ушёл на сохранение имени");
    crate::disk::wait();
    assert!(vault.path().join("Яблоко.md").exists(), "набранное имя потеряно");
    h.escape();
    renaming(&mut h, vault.path().join("Чай.md"), "Чай");
    let id = row(&h, "Яблоко");
    right_on(&mut h, id);
    assert_eq!(target(&h).as_deref(), Some("Яблоко"), "без новых имён меню не выпало");
}

#[test]
fn a_click_on_a_row_inside_the_folder_being_renamed_uses_its_new_path() {
    for menu in [true, false] {
        let (vault, mut h) = start();
        let id = row(&h, "Проекты");
        let at = bounds(&h, id).center();
        h.click(at.x, at.y);
        renaming(&mut h, vault.path().join("Проекты"), "Работа");
        let at = bounds(&h, row(&h, "Кофемолка")).center();
        let note = vault.path().join("Работа").join("Кофемолка.md");
        if menu {
            right(&mut h, at);
            assert_eq!(h.app.file_menu().map(|menu| menu.targets.clone()), Some(vec![note]));
        } else {
            h.click(at.x, at.y);
            crate::disk::wait();
            h.deliver();
            assert_eq!(h.app.tabs.active().path(), Some(note.as_path()));
        }
    }
}
