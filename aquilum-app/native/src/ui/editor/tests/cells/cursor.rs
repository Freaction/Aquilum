use masonry::core::CursorIcon;

use super::*;
use crate::test_dir::{TOUCH, primary};

const NOTE: &str = "| a | b | c | d | e | f |\n| --- | --- | --- | --- | --- | --- |\n| 1 | 2 | 3 | 4 | 5 | 6 |\n<!--q-table:{\"merges\":[],\"cols\":[200,200,200,200,200,200]}-->\n\nмежду\n\n| - [ ] дело | [ссылка](https://a.b) |\n| --- | --- |\n| текст | 2 |\n\nпосле";

fn points() -> Vec<Point> {
    [7.0, 229.0, 403.0, 589.0].iter().flat_map(|&x| (1..360).step_by(2).map(move |y| Point::new(x, f64::from(y)))).collect()
}

fn icons(root: &mut RenderRoot, points: impl Iterator<Item = Point>) -> Vec<(Point, CursorIcon)> {
    points
        .map(|at| {
            root.handle_pointer_event(moved(MOUSE, pointer_at(at.x, at.y, 1.0)));
            (at, root.cursor_icon())
        })
        .collect()
}

fn open(root: &mut RenderRoot, index: usize) -> Rect {
    let (.., rect) = root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[index];
    click(root, rect.x1 - 4.0, rect.center().y);
    assert!(in_cell(root), "ячейка не открылась");
    cell_box(root).inflate(2.0, 2.0)
}

fn thumb(root: &mut RenderRoot) -> Point {
    icons(root, points().into_iter()).into_iter().find(|(_, icon)| *icon == CursorIcon::Grab).expect("у широкой таблицы нет ползунка").0
}

#[test]
fn an_open_cell_leaves_the_pointer_over_everything_else_as_it_was() {
    use CursorIcon::*;
    let (mut root, _) = bench(NOTE);
    let before = icons(&mut root, points().into_iter());
    for kind in [Grab, ColResize, RowResize, Move, Pointer, Text, Default] {
        assert!(before.iter().any(|(_, icon)| *icon == kind), "в заметке нет указателя {kind:?}");
    }
    for index in [12, 6] {
        let cell = open(&mut root, index);
        let after = icons(&mut root, points().into_iter());
        let changed: Vec<_> = before.iter().zip(&after).filter(|(was, now)| was.1 != now.1 && !cell.contains(was.0)).map(|(was, now)| (was.0, was.1, now.1)).collect();
        assert!(changed.is_empty(), "ячейка {index}: вне открытой ячейки указатель изменился в {} точках, первые {:?}", changed.len(), &changed[..changed.len().min(6)]);
    }
}

#[test]
fn the_pointer_at_a_point_does_not_depend_on_where_it_came_from() {
    let (mut root, _) = bench(NOTE);
    open(&mut root, 12);
    let forth = icons(&mut root, points().into_iter());
    let mut back = icons(&mut root, points().into_iter().rev());
    back.reverse();
    assert_eq!(forth, back);
}

#[test]
fn a_finger_takes_the_bar_of_another_table_while_a_cell_is_open() {
    let (mut root, _) = bench(NOTE);
    let at = thumb(&mut root);
    open(&mut root, 12);
    root.handle_pointer_event(moved(TOUCH, pointer_at(at.x, at.y, 1.0)));
    assert!(crate::ui::keymap::pointer::thumb(root.cursor_icon()), "палец над ползунком соседней таблицы видит {:?}", root.cursor_icon());
    assert_eq!(root.get_widget_with_tag(TAG).unwrap().inner().hovered_table(), None, "палец оставил наведение на таблице");
    root.handle_pointer_event(moved(MOUSE, pointer_at(at.x, at.y, 1.0)));
    assert_eq!(root.get_widget_with_tag(TAG).unwrap().inner().hovered_table(), Some(0), "соседняя таблица не подсвечена под мышью");
    assert!(in_cell(&root), "наведение на соседнюю таблицу закрыло ячейку");
}

#[test]
fn a_held_bar_keeps_the_hand_wherever_the_pointer_goes() {
    let (mut root, _) = bench(NOTE);
    let at = thumb(&mut root);
    open(&mut root, 12);
    let mut held = pointer_at(at.x, at.y, 1.0);
    held.buttons.insert(PointerButton::Primary);
    root.handle_pointer_event(moved(MOUSE, pointer_at(at.x, at.y, 1.0)));
    root.handle_pointer_event(PointerEvent::Down(primary(held.clone())));
    let away = PointerState { position: masonry::dpi::PhysicalPosition::new(at.x + 60.0, at.y + 90.0), ..held };
    root.handle_pointer_event(moved(MOUSE, away.clone()));
    assert_eq!(root.cursor_icon(), CursorIcon::Grab, "ползунок в руке, а указатель другой");
    root.handle_pointer_event(PointerEvent::Up(primary(away.clone())));
    root.handle_pointer_event(moved(MOUSE, pointer_at(at.x + 60.0, at.y + 90.0, 1.0)));
    assert_ne!(root.cursor_icon(), CursorIcon::Grab, "ползунок отпущен, а рука осталась");
}

#[test]
fn a_finger_takes_columns_rows_and_borders_only_after_a_hold() {
    use crate::ui::keymap::pointer::{drags, holds};
    let (mut root, probe) = bench(GRID);
    let cells = centers(&mut root);
    let edge = root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[0].2;
    let border = crate::ui::tokens::size::EDITOR_TABLE_CELL_PADDING;
    let column = Point::new(cells[0].x, edge.y0 - border - 14.0);
    let row = Point::new(edge.x0 - border - 14.0, cells[2].y);
    let (wide, tall) = (Point::new(edge.x1 + border, cells[0].y), Point::new(cells[0].x, edge.y1 + border));
    for at in [column, row, wide, tall] {
        root.handle_pointer_event(moved(TOUCH, pointer_at(at.x, at.y, 1.0)));
        assert!(holds(root.cursor_icon()) && !drags(root.cursor_icon()), "палец без удержания берёт {at:?}: {:?}", root.cursor_icon());
        root.handle_pointer_event(moved(MOUSE, pointer_at(at.x, at.y, 1.0)));
        assert!(drags(root.cursor_icon()), "мышь не берёт {at:?}: {:?}", root.cursor_icon());
    }
    probe.seen();
    for at in [column, row] {
        hold_touch(&mut root, (at.x, at.y), (at.x, at.y));
        let seen = probe.seen();
        assert!(seen.len() == 1 && seen[0].starts_with("меню"), "удержание без сдвига не открыло меню: {seen:?}");
        assert_eq!(text(&root), GRID);
    }
    hold_touch(&mut root, (column.x, column.y), (cells[1].x + 60.0, column.y));
    assert!(text(&root).starts_with("| b | a |"), "удержанный столбец не переехал: {}", text(&root));
    assert_eq!(probe.seen(), Vec::<String>::new(), "после переноса открылось меню");
    hold_touch(&mut root, (wide.x, wide.y), (wide.x + 40.0, wide.y));
    assert!(text(&root).contains("[190,150]"), "удержанная граница не сдвинулась: {}", text(&root));
}

#[test]
fn a_border_lights_up_under_the_mouse_or_a_held_finger_but_never_while_a_finger_scrolls() {
    let lit = |root: &RenderRoot| root.get_widget_with_tag(TAG).unwrap().inner().table_line();
    for (scroll, expected) in [(wheel as fn(&mut RenderRoot, (f64, f64), (f64, f64)), true), (swipe, false)] {
        let (mut root, _) = bench(NOTE);
        let mut seen = false;
        for _ in 0..60 {
            scroll(&mut root, (300.0, 50.0), (-10.0, 0.0));
            seen |= lit(&root);
        }
        assert_eq!(seen, expected, "граница под указателем подсвечена не так при прокрутке");
    }
    let (mut root, _) = bench(GRID);
    let cell = root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[0].2;
    let border = crate::ui::tokens::size::EDITOR_TABLE_CELL_PADDING;
    for at in [Point::new(cell.x1 + border, cell.center().y), Point::new(cell.center().x, cell.y1 + border)] {
        let state = PointerState { count: 0, ..pointer_at(at.x, at.y, 1.0) };
        root.handle_pointer_event(moved(TOUCH, state.clone()));
        assert!(!lit(&root), "граница подсвечена до удержания");
        root.handle_pointer_event(PointerEvent::Down(PointerButtonEvent { pointer: TOUCH, button: Some(PointerButton::Primary), state: state.clone() }));
        assert!(lit(&root), "взятая пальцем граница не подсвечена");
        root.handle_pointer_event(PointerEvent::Up(PointerButtonEvent { pointer: TOUCH, button: Some(PointerButton::Primary), state }));
        assert!(!lit(&root), "отпущенная граница осталась подсвеченной");
    }
}
