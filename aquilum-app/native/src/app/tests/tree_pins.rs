use super::*;
use masonry::core::WidgetId;
use masonry::kurbo::Rect;
use std::path::PathBuf;

fn rect(h: &Harness, id: WidgetId) -> Rect {
    h.root.get_widget(id).unwrap().ctx().bounding_box()
}

fn counted(h: &mut Harness) {
    assert!(wait_until(500, 10, || {
        h.app.tree.poll(&mut h.root);
        h.app.tree.counted()
    }), "число элементов не посчитано");
}

fn folder_with_notes(h: &mut Harness, name: &str, notes: usize) -> PathBuf {
    let folder = h.vault.path().join(name);
    std::fs::create_dir(&folder).unwrap();
    for i in 0..notes {
        std::fs::write(folder.join(format!("заметка {i:02}.md")), "").unwrap();
    }
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&folder));
    folder
}

fn open_folder(h: &mut Harness, name: &str) {
    let center = rect(h, h.app.tree.row_id(name).expect("строка папки")).center();
    h.click(center.x, center.y);
}

fn scroll_tree(h: &mut Harness, dy: f64) {
    let center = rect(h, h.app.tree.scroll_id().unwrap()).center();
    h.scroll((center.x, center.y), 1.0, (0.0, dy));
    h.settle();
    h.deliver();
}

#[test]
fn folder_rows_count_everything_inside_at_any_depth() {
    let mut h = Harness::new();
    counted(&mut h);
    let folder = folder_with_notes(&mut h, "Проекты", 2);
    assert_eq!(h.app.tree.items("Проекты"), Some(2));
    let nested = folder.join("Вложенная");
    std::fs::create_dir(&nested).unwrap();
    std::fs::write(nested.join("глубоко.md"), "").unwrap();
    std::fs::write(nested.join("картинка.png"), "").unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&nested));
    assert_eq!(h.app.tree.items("Проекты"), Some(5), "не учтены вложенная папка, заметка и картинка");
    std::fs::remove_file(nested.join("глубоко.md")).unwrap();
    h.app.tree.paths_changed(&mut h.root, &[nested.join("глубоко.md")]);
    assert_eq!(h.app.tree.items("Проекты"), Some(4));
    std::fs::remove_dir_all(&nested).unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&nested));
    assert_eq!(h.app.tree.items("Проекты"), Some(2));
    std::fs::remove_dir_all(&folder).unwrap();
    h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&folder));
    assert_eq!(h.app.tree.items("Проекты"), None);
}

#[test]
fn expanded_folder_stays_pinned_and_a_click_on_it_collapses_the_folder() {
    let mut h = Harness::new();
    folder_with_notes(&mut h, "Проекты", 60);
    open_folder(&mut h, "Проекты");
    assert!(h.app.tree.pinned_names(&h.root).is_empty(), "папка закреплена, пока её строка на месте");
    scroll_tree(&mut h, -400.0);
    assert_eq!(h.app.tree.pinned_names(&h.root), ["Проекты"]);
    let tree = rect(&h, h.app.tree.scroll_id().unwrap());
    h.click(tree.x0 + 60.0, tree.y0 + 10.0);
    assert!(h.app.tree.pinned_names(&h.root).is_empty(), "после сворачивания папка осталась закреплённой");
    assert_eq!(h.app.tree.names(), ["Проекты", "a"]);
    assert!(h.app.tree.offset() < 40.0, "дерево не вернулось к строке свёрнутой папки: {}", h.app.tree.offset());
}

#[test]
fn a_note_opened_far_down_an_open_folder_shows_that_folder_pinned_without_scrolling() {
    let mut h = Harness::new();
    counted(&mut h);
    let folder = folder_with_notes(&mut h, "Проекты", 60);
    open_folder(&mut h, "Проекты");
    h.settle();
    h.deliver();
    assert!(h.open(folder.join("заметка 55.md")));
    h.settle();
    h.deliver();
    assert!(h.app.tree.offset() > 0.0, "список не прокрутился к открытой заметке");
    assert_eq!(h.app.tree.pinned_names(&h.root), ["Проекты"], "закреплённая папка не появилась без прокрутки");
}

#[test]
fn the_next_folder_pushes_the_pinned_one_away_and_takes_its_place() {
    use crate::ui::tokens::size;
    let mut h = Harness::new();
    folder_with_notes(&mut h, "Base", 30);
    folder_with_notes(&mut h, "Files", 30);
    open_folder(&mut h, "Files");
    open_folder(&mut h, "Base");
    let step = size::SIDEBAR_ITEM_PADDING * 2.0 + size::SIDEBAR_ICON_SIZE + size::SPACE_2;
    scroll_tree(&mut h, -(31.0 * step - 20.0));
    assert_eq!(h.app.tree.pinned_names(&h.root), ["Base"]);
    assert_eq!(h.app.tree.pinned_tops(&h.root), [20.0 - step], "закреплённая папка не уезжает вместе со своей последней строкой");
    let tree = rect(&h, h.app.tree.scroll_id().unwrap());
    let next = rect(&h, h.app.tree.row_id("Files").expect("строка следующей папки"));
    assert_eq!(next.y0 - tree.y0, 20.0, "следующая папка не встала сразу под уезжающей");
    h.snapshot("pins-pushed.png");
    scroll_tree(&mut h, -26.0);
    assert_eq!(h.app.tree.pinned_names(&h.root), ["Files"], "следующая папка не заняла место прежней");
    assert_eq!(h.app.tree.pinned_tops(&h.root), [0.0]);
    scroll_tree(&mut h, 26.0);
    h.click(tree.x0 + 60.0, tree.y0 + 25.0);
    assert_eq!(h.app.tree.names().len(), 33, "щелчок под уезжающей папкой не свернул следующую: {:?}", h.app.tree.names());
}
