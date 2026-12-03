use super::*;
use crate::app::file_menu::FileCommand;
use crate::ui::file_tree::{Decor, FileTree};
use crate::ui::menu::MenuChoice;
use masonry::core::WidgetId;
use masonry::kurbo::{Point, Rect};

fn rect(h: &Harness, id: WidgetId) -> Rect {
    h.root.get_widget(id).unwrap().ctx().border_box()
}

fn open_menu(h: &mut Harness, path: &std::path::Path) -> WidgetId {
    h.app.open_file_menu(&mut h.root, vec![path.to_path_buf()], path.to_path_buf(), path.is_dir(), Point::new(300.0, 200.0), None);
    let Some(Popup::FileMenu { layer, .. }) = &h.app.popup else { panic!("меню не открыто") };
    let layer = *layer;
    let _ = h.root.redraw();
    layer
}

#[test]
fn folder_menu_opens_the_palette_on_hover_and_paints_the_folder() {
    let mut h = Harness::new();
    let folder = h.vault.path().join("Проекты");
    std::fs::create_dir(&folder).unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&folder));
    let layer = open_menu(&mut h, &folder);
    let color = h.app.menu_item(FileCommand::Color);
    let closed = rect(&h, layer).width();
    h.act(layer, MenuChoice::Hover(color));
    assert!(rect(&h, layer).width() > closed + 100.0, "палитра не открылась справа от меню");
    h.act(layer, MenuChoice::Hover(0));
    assert_eq!(rect(&h, layer).width(), closed, "палитра не закрылась при наведении на другой пункт");
    h.act(layer, MenuChoice::Hover(color));
    h.act(layer, MenuChoice::Sub(color, 3));
    assert_eq!(h.app.tree.decor(Decor::Color, &folder), Some("green"));
    assert!(h.app.popup.is_none(), "меню осталось после выбора цвета");
    let reopened = FileTree::new(Some(h.vault.path().to_path_buf()), h._data.path(), std::sync::Arc::new(|| {}));
    assert_eq!(reopened.decor(Decor::Color, &folder), Some("green"), "цвет не сохранился");
    let layer = open_menu(&mut h, &folder);
    h.act(layer, MenuChoice::Hover(color));
    h.act(layer, MenuChoice::Sub(color, 0));
    assert_eq!(h.app.tree.decor(Decor::Color, &folder), None, "«Без цвета» не сбросил цвет");
}

#[test]
fn a_file_gets_a_color_and_an_icon_from_its_own_submenus() {
    let mut h = Harness::new();
    let note = h.vault.path().join("a.md");
    std::fs::write(&note, "текст").unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&note));
    let layer = open_menu(&mut h, &note);
    let (color, symbol) = (h.app.menu_item(FileCommand::Color), h.app.menu_item(FileCommand::Symbol));
    let closed = rect(&h, layer).width();
    h.act(layer, MenuChoice::Hover(symbol));
    let grid = rect(&h, layer).width() - closed;
    h.act(layer, MenuChoice::Hover(color));
    assert!(grid > 100.0 && rect(&h, layer).width() - closed != grid, "у иконок своя сетка, у цвета — свой список");
    h.act(layer, MenuChoice::Sub(color, 5));
    let layer = open_menu(&mut h, &note);
    h.act(layer, MenuChoice::Hover(symbol));
    h.act(layer, MenuChoice::Sub(symbol, 1));
    assert_eq!((h.app.tree.decor(Decor::Color, &note), h.app.tree.decor(Decor::Icon, &note)), (Some("blue"), Some("star")));
    let reopened = FileTree::new(Some(h.vault.path().to_path_buf()), h._data.path(), std::sync::Arc::new(|| {}));
    assert_eq!(reopened.decor(Decor::Icon, &note), Some("star"), "иконка не сохранилась");
    let layer = open_menu(&mut h, &note);
    h.act(layer, MenuChoice::Sub(symbol, 0));
    assert_eq!((h.app.tree.decor(Decor::Color, &note), h.app.tree.decor(Decor::Icon, &note)), (Some("blue"), None), "«Без иконки» убрал только иконку");
}
