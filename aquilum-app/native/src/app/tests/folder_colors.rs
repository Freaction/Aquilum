use super::*;
use crate::app::file_menu::FileCommand;
use crate::ui::file_tree::{Decor, FileTree};
use crate::ui::menu::MenuChoice;
use masonry::core::WidgetId;
use masonry::kurbo::{Point, Rect};

fn rect(h: &Harness, id: WidgetId) -> Rect {
    h.root.get_widget(id).unwrap().ctx().border_box()
}

fn icon_grid(widget: masonry::core::WidgetRef<'_, dyn masonry::core::Widget>) -> Option<Rect> {
    if widget.inner().accessibility_role() == masonry::accesskit::Role::Grid {
        return Some(widget.ctx().bounding_box());
    }
    widget.children().into_iter().find_map(icon_grid)
}

fn open_menu(h: &mut Harness, path: &std::path::Path) -> WidgetId {
    open_menu_at(h, path, Point::new(300.0, 200.0))
}

fn open_menu_at(h: &mut Harness, path: &std::path::Path, at: Point) -> WidgetId {
    h.app.open_file_menu(&mut h.root, vec![path.to_path_buf()], path.to_path_buf(), path.is_dir(), at, None);
    let Some(Popup::FileMenu(crate::app::file_menu::FileMenu { layer, .. })) = &h.app.popup else { panic!("меню не открыто") };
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
    let reopened = FileTree::new(crate::memory::Memory::open(Some(h.vault.path())), None, std::sync::Arc::new(|| {}));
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
    crate::ui::menu::Menu::search(&mut h.root, layer, "звезда");
    let _ = h.root.redraw();
    let cells = icon_grid(h.root.get_widget(layer).unwrap()).expect("сетка иконок");
    let _ = h.click(cells.x0 + 8.0, cells.y0 + 8.0);
    assert_eq!((h.app.tree.decor(Decor::Color, &note), h.app.tree.decor(Decor::Icon, &note)), (Some("blue"), Some("star")), "поиск «звезда» не дал звезду первой");
    let reopened = FileTree::new(crate::memory::Memory::open(Some(h.vault.path())), None, std::sync::Arc::new(|| {}));
    assert_eq!(reopened.decor(Decor::Icon, &note), Some("star"), "иконка не сохранилась");
    let layer = open_menu(&mut h, &note);
    h.act(layer, MenuChoice::Sub(symbol, 0));
    assert_eq!((h.app.tree.decor(Decor::Color, &note), h.app.tree.decor(Decor::Icon, &note)), (Some("blue"), None), "«Без иконки» убрал только иконку");
}

#[test]
fn a_submenu_at_the_corner_of_the_window_stays_inside_and_takes_clicks() {
    for width in [f64::from(W), 400.0] {
        submenu_stays_inside(width);
    }
}

fn submenu_stays_inside(width: f64) {
    let mut h = Harness::new();
    let note = h.vault.path().join("a.md");
    std::fs::write(&note, "текст").unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&note));
    let window = Rect::new(0.0, 0.0, width, f64::from(H));
    h.app.window_resized(&mut h.root, window.size());
    let layer = open_menu_at(&mut h, &note, Point::new(window.x1 - 4.0, window.y1 - 4.0));
    let symbol = h.app.menu_item(FileCommand::Symbol);
    h.act(layer, MenuChoice::Hover(symbol));
    let _ = h.root.redraw();
    let panel = {
        let menu = h.root.get_widget(layer).unwrap();
        menu.children().into_iter().skip(1).find(|panel| !panel.ctx().is_stashed()).expect("подменю иконок не открылось").ctx().bounding_box()
    };
    assert!(window.contains(panel.origin()) && window.contains(Point::new(panel.x1, panel.y1)), "подменю {panel:?} вышло за окно {window:?}");
    let cells = icon_grid(h.root.get_widget(layer).unwrap()).expect("сетка иконок");
    let _ = h.click(cells.x0 + 8.0, panel.y1 - 16.0);
    assert!(h.app.tree.decor(Decor::Icon, &note).is_some(), "щелчок по подменю закрыл меню вместо выбора иконки");
}
