use masonry::app::RenderRoot;
use masonry::core::{Widget, WidgetRef};
use masonry::kurbo::{Axis, Point, Rect, Size};

use super::item::MenuItem;
use super::{Entry, Menu};
use crate::ui::tokens::size;
use crate::ui::widgets::{Rule, beside};

fn rows(divided: bool) -> Vec<(f64, bool)> {
    let entries = [
        Entry { label: "Отменить", icon: None, disabled: false, divided: false },
        Entry { label: "Копировать", icon: None, disabled: false, divided },
    ];
    let mut root = RenderRoot::new(Menu::entries("меню", &entries).erased(), |_| {}, crate::test_dir::options(300, 300, 1.0));
    let _ = root.redraw();
    let mut list: WidgetRef<'_, dyn Widget> = root.get_layer_root(0);
    while list.children().len() == 1 {
        list = list.children()[0];
    }
    list.children().iter().map(|child| (child.ctx().bounding_box().y0, child.downcast::<Rule>().is_some())).collect()
}

#[test]
fn a_menu_stays_inside_the_safe_area() {
    let (area, menu) = (Rect::new(0.0, 40.0, 360.0, 700.0), Size::new(180.0, 140.0));
    assert_eq!(beside(Rect::new(300.0, 0.0, 340.0, 20.0), menu, area, Axis::Vertical, false), (Point::new(160.0, 48.0), 140.0), "под строкой состояния, правым краем к правому краю кнопки");
    assert_eq!(beside(Rect::new(10.0, 650.0, 60.0, 670.0), menu, area, Axis::Vertical, false), (Point::new(10.0, 506.0), 140.0), "у нижнего края — над выделением");
    assert_eq!(beside(Rect::new(10.0, 100.0, 60.0, 120.0), menu, area, Axis::Vertical, false), (Point::new(10.0, 124.0), 140.0), "под выделением");
}

#[test]
fn a_tall_menu_scrolls_on_the_roomier_side_and_never_covers_the_trigger() {
    let (area, menu) = (Rect::new(0.0, 40.0, 360.0, 400.0), Size::new(180.0, 500.0));
    for trigger in [Rect::new(10.0, 150.0, 60.0, 170.0), Rect::new(10.0, 250.0, 60.0, 270.0)] {
        let (at, height) = beside(trigger, menu, area, Axis::Vertical, false);
        let placed = Rect::from_origin_size(at, Size::new(menu.width, height));
        assert!(placed.y1 <= trigger.y0 || placed.y0 >= trigger.y1, "меню накрыло строку {trigger:?}: {placed:?}");
        assert!(placed.y0 >= area.y0 && placed.y1 <= area.y1, "меню вышло за область: {placed:?}");
        assert!(height < menu.height && height >= (trigger.y0 - area.y0).max(area.y1 - trigger.y1) - size::SPACE_4 - size::SPACE_8 - 1.0, "высота не по большей стороне: {height}");
    }
}

#[test]
fn a_divider_separates_groups_by_its_own_height() {
    let plain = rows(false);
    let divided = rows(true);
    assert_eq!(divided.iter().map(|&(_, rule)| rule).collect::<Vec<_>>(), [false, true, false], "линия между пунктами");
    let shift = divided[2].0 - plain[1].0;
    assert!((shift - (size::BORDER_1 + 2.0 * size::SPACE_4 + size::GAP_XS)).abs() < 0.5, "второй пункт сдвинут на {shift}");
}

fn frame(widget: WidgetRef<'_, dyn Widget>) -> Rect {
    widget.ctx().border_box() + widget.ctx().window_transform().translation()
}

#[test]
fn items_sit_four_pixels_inside_the_menu_and_layers_keep_fractional_positions() {
    let entries = [Entry { label: "Копировать", icon: None, disabled: false, divided: false }, Entry { label: "Вставить", icon: None, disabled: false, divided: false }];
    let mut root = RenderRoot::new(Menu::entries("меню", &entries).erased(), |_| {}, crate::test_dir::options(300, 300, 1.0));
    let _ = root.redraw();
    let menu = root.get_layer_root(0);
    let mut list = menu;
    while list.children().len() == 1 {
        list = list.children()[0];
    }
    let (outer, item) = (frame(menu), frame(list.children()[0]));
    assert_eq!((item.x0 - outer.x0, item.y0 - outer.y0, outer.x1 - item.x1), (size::PADDING_2XS, size::PADDING_2XS, size::PADDING_2XS));
    let at = Point::new(10.25, 20.5);
    root.add_layer(Menu::entries("слой", &entries), at);
    let _ = root.redraw();
    assert_eq!(root.get_layer_root(1).ctx().window_transform().translation().to_point(), at, "слой округлён до целого пикселя");
}

fn count<W: Widget + masonry::core::FromDynWidget + ?Sized>(widget: WidgetRef<'_, dyn Widget>) -> usize {
    usize::from(widget.downcast::<W>().is_some()) + widget.children().into_iter().map(count::<W>).sum::<usize>()
}

#[test]
fn a_searchable_menu_filters_its_items_moves_with_arrows_and_keeps_the_indices() {
    let entries = [
        Entry { label: "Копировать", icon: None, disabled: false, divided: false },
        Entry { label: "Вставить", icon: None, disabled: false, divided: true },
        Entry { label: "Как текст вставить", icon: None, disabled: false, divided: false },
    ];
    let menu = Menu::searchable("меню", &entries, "Найти");
    let (layer, field) = (menu.id(), menu.widget.search_field());
    let mut root = RenderRoot::new(menu.erased(), |_| {}, crate::test_dir::options(300, 300, 1.0));
    let _ = root.redraw();
    let shown = |root: &RenderRoot| (count::<MenuItem>(root.get_layer_root(0)), count::<Rule>(root.get_layer_root(0)));
    assert!(field.is_some_and(|field| root.has_widget(field)), "нет поля поиска");
    assert_eq!((shown(&root), Menu::chosen(&root, layer)), ((3, 2), Some(0)), "все пункты, линия группы и линия под полем");
    Menu::search(&mut root, layer, "ВСТА");
    let _ = root.redraw();
    assert_eq!((shown(&root), Menu::chosen(&root, layer)), ((2, 1), Some(1)), "совпадение с начала идёт первым, линии группы нет");
    Menu::step(&mut root, layer, true);
    assert_eq!(Menu::chosen(&root, layer), Some(2));
    Menu::step(&mut root, layer, true);
    assert_eq!(Menu::chosen(&root, layer), Some(1), "стрелка идёт по кругу");
    Menu::search(&mut root, layer, "щщщ");
    let _ = root.redraw();
    assert_eq!((shown(&root), Menu::chosen(&root, layer)), ((0, 1), None));
    Menu::search(&mut root, layer, "");
    let _ = root.redraw();
    assert_eq!(shown(&root), (3, 2), "пустой запрос возвращает все пункты и группы");
}

#[test]
fn any_menu_can_highlight_the_item_the_keys_point_at() {
    let menu = Menu::new("меню", &["Один", "Два", "Три"]);
    let layer = menu.id();
    let mut root = RenderRoot::new(menu.erased(), |_| {}, crate::test_dir::options(300, 300, 1.0));
    let _ = root.redraw();
    let current = |root: &RenderRoot| {
        let mut found = Vec::new();
        fn walk(widget: WidgetRef<'_, dyn Widget>, found: &mut Vec<bool>) {
            if let Some(item) = widget.downcast::<MenuItem>() {
                found.push(item.inner().current);
            }
            widget.children().into_iter().for_each(|child| walk(child, found));
        }
        walk(root.get_layer_root(0), &mut found);
        found
    };
    assert_eq!(current(&root), [false, false, false]);
    Menu::point(&mut root, layer, 2);
    assert_eq!(current(&root), [false, false, true]);
    Menu::point(&mut root, layer, 0);
    assert_eq!(current(&root), [true, false, false]);
}

#[test]
fn offered_items_mark_what_was_typed() {
    let labels = ["Проект Альфа", "Альфа", "Бета"];
    let menu = Menu::offered("подсказки", &labels, "АЛЬФ", Rule::separator().id());
    let mut root = RenderRoot::new(menu.erased(), |_| {}, crate::test_dir::options(400, 300, 1.0));
    let _ = root.redraw();
    let mut marked = Vec::new();
    fn walk(widget: WidgetRef<'_, dyn Widget>, marked: &mut Vec<Option<std::ops::Range<usize>>>) {
        if let Some(item) = widget.downcast::<MenuItem>() {
            marked.push(item.inner().found.clone());
        }
        widget.children().into_iter().for_each(|child| walk(child, marked));
    }
    walk(root.get_layer_root(0), &mut marked);
    let marked: Vec<Option<&str>> = marked.into_iter().zip(labels).map(|(found, label)| found.map(|found| &label[found])).collect();
    assert_eq!(marked, [Some("Альф"), Some("Альф"), None]);
}

#[test]
fn a_searchable_menu_is_wide_enough_for_its_hint() {
    let width = |hint: &str| {
        let entries = [Entry { label: "Дата", icon: None, disabled: false, divided: false }];
        let mut root = RenderRoot::new(Menu::entries("основа", &entries).erased(), |_| {}, crate::test_dir::options(600, 300, 1.0));
        root.add_layer(Menu::searchable("меню", &entries, hint), Point::ZERO);
        let _ = root.redraw();
        root.get_layer_root(1).ctx().bounding_box().width()
    };
    let (short, long) = (width("Найти"), width("Найти команду с очень длинной подсказкой"));
    assert!(long > short + 150.0, "меню не расширилось под подсказку: {short} и {long}");
}
