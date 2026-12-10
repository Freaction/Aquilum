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
    assert_eq!(root.get_widget_with_tag(TAG).unwrap().inner().hovered_table(), Some(0), "соседняя таблица не подсвечена под указателем");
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
