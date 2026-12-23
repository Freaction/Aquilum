use super::*;

#[test]
fn clicks_taps_and_double_clicks_land_on_the_same_places_in_a_cell_as_in_a_note() {
    type Gesture = fn(&mut RenderRoot, f64, f64);
    let gestures: [(&str, Gesture); 3] = [("щелчок", |root, x, y| click(root, x, y)), ("двойной щелчок", |root, x, y| tap(root, x, y, 2, 0.0)), ("касание", |root, x, y| tap_touch(root, x, y))];
    for value in VALUES {
        for (name, gesture) in gestures {
            for x in [6, 40, 90, 180] {
                let run = |cell: bool| {
                    let (mut root, probe) = entered(value, cell);
                    let (wx, wy) = at(&root, f64::from(x));
                    gesture(&mut root, wx, wy);
                    outcome(&root, &probe, cell)
                };
                assert_eq!(run(true), run(false), "{name} в {x} по {value:?}");
            }
        }
    }
}

#[test]
fn the_first_press_on_a_closed_cell_does_what_it_does_in_a_note() {
    for value in VALUES.into_iter().filter(|value| !value.starts_with('[')) {
        for (count, drags) in [(1, 0.0), (2, 0.0), (3, 0.0), (1, 70.0)] {
            for x in [6.0, 40.0, 90.0, 180.0] {
                let run = |cell: bool| {
                    let (mut root, probe) = bench(&if cell { table(value) } else { value.to_owned() });
                    if !cell {
                        named(&mut root, NamedKey::End);
                    }
                    let origin = if cell { root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[0].2.origin() } else { Point::new(crate::ui::tokens::size::CARET_WIDTH, 0.0) };
                    let from = (origin.x + x, origin.y + 12.0);
                    if drags > 0.0 { drag(&mut root, from, (from.0 + drags, from.1)) } else { tap(&mut root, from.0, from.1, count, 0.0) }
                    outcome(&root, &probe, cell)
                };
                assert_eq!(run(true), run(false), "нажатий {count}, протяжка {drags}, в {x} по {value:?}");
            }
        }
    }
}

#[test]
fn dragging_inside_a_cell_selects_text_like_a_note() {
    for value in VALUES {
        for (from, to) in [(4, 60), (60, 4), (20, 150), (150, 0), (40, 380)] {
            for touch in [false, true] {
                let run = |cell: bool| {
                    let (mut root, probe) = entered(value, cell);
                    let (a, b) = (at(&root, f64::from(from)), at(&root, f64::from(to)));
                    if touch { drag_touch(&mut root, a, b) } else { drag(&mut root, a, b) }
                    outcome(&root, &probe, cell)
                };
                assert_eq!(run(true), run(false), "протяжка {from}→{to} касанием {touch} по {value:?}");
            }
        }
    }
}

fn button(root: &mut RenderRoot, at: Point, button: PointerButton, modifiers: Modifiers) {
    let state = PointerState { modifiers, ..pointer_at(at.x, at.y, 1.0) };
    root.handle_pointer_event(moved(MOUSE, state.clone()));
    let mut down = state.clone();
    down.buttons.insert(button);
    root.handle_pointer_event(PointerEvent::Down(PointerButtonEvent { pointer: MOUSE, button: Some(button), state: down }));
    root.handle_pointer_event(PointerEvent::Up(PointerButtonEvent { pointer: MOUSE, button: Some(button), state }));
    let _ = root.redraw();
}

fn copied(root: &mut RenderRoot, probe: &Probe) -> Vec<String> {
    probe.seen();
    press(root, Key::Character("c".into()), command());
    probe.seen()
}

#[test]
fn cells_are_selected_from_the_edited_one_by_drag_touch_and_shift_click() {
    let (mut root, probe) = bench(GRID);
    let cells = centers(&mut root);
    let point = |i: usize| (cells[i].x, cells[i].y);
    for touch in [false, true] {
        click(&mut root, cells[0].x, cells[0].y);
        assert_eq!(focus(&root).0, "a");
        if touch { drag_touch(&mut root, point(0), point(3)) } else { drag(&mut root, point(0), point(3)) }
        assert!(!in_cell(&root), "выделение ячеек оставило открытой ячейку");
        assert_eq!(copied(&mut root, &probe), ["копия a\tb\n1\t[[Цель]]"], "касание {touch}");
        named(&mut root, NamedKey::Escape);
    }
    click(&mut root, cells[0].x, cells[0].y);
    button(&mut root, cells[5], PointerButton::Primary, Modifiers::SHIFT);
    assert_eq!(copied(&mut root, &probe), ["копия a\tb\n1\t[[Цель]]\nx\ty"]);
    assert_eq!(text(&root), GRID);
}

#[test]
fn right_click_offers_the_table_menu_for_the_selection_or_the_cell_under_it() {
    let (mut root, probe) = bench(GRID);
    let cells = centers(&mut root);
    probe.seen();
    let menu = |root: &mut RenderRoot, i: usize| {
        button(root, cells[i], PointerButton::Secondary, Modifiers::empty());
        probe.seen()
    };
    let merge = |seen: &[String]| seen.len() == 1 && seen[0].starts_with("меню") && seen[0].contains("Merge");
    assert!(!merge(&menu(&mut root, 4)), "одна ячейка предлагает объединение");
    click(&mut root, cells[0].x, cells[0].y);
    drag(&mut root, (cells[0].x, cells[0].y), (cells[3].x, cells[3].y));
    assert!(merge(&menu(&mut root, 3)), "правый щелчок по выделению не предложил объединить");
    assert_eq!(copied(&mut root, &probe), ["копия a\tb\n1\t[[Цель]]"], "правый щелчок внутри выделения сбросил его");
    let single = menu(&mut root, 5);
    assert!(single.len() == 1 && !merge(&single), "{single:?}");
    assert_eq!(copied(&mut root, &probe), ["копия y"], "правый щелчок вне выделения не выбрал ячейку под ним");
}

#[test]
fn a_link_in_a_closed_cell_opens_and_in_the_open_one_works_like_a_note() {
    let (mut root, probe) = bench(GRID);
    let cells = centers(&mut root);
    let link = Point::new(cells[3].x - 55.0, cells[3].y);
    click(&mut root, cells[2].x, cells[2].y);
    probe.seen();
    click(&mut root, link.x, link.y);
    assert_eq!(probe.seen(), ["открыть Цель"], "щелчок по ссылке закрытой ячейки");
    assert_eq!(focus(&root).0, "1", "ссылка увела каретку из открытой ячейки");
}

#[test]
fn a_tap_on_a_phone_puts_the_keyboard_into_the_cell() {
    let (mut root, _) = bench(&table("a"));
    tap_touch(&mut root, 60.0, 55.0);
    typing(&mut root, "т");
    named(&mut root, NamedKey::Enter);
    typing(&mut root, "- п");
    assert_eq!(focus(&root), ("aт\n- п".to_owned(), "aт\n- п".len(), String::new()));
    assert!(text(&root).starts_with("| aт<br>- п | b |"), "{}", text(&root));
}

#[test]
fn the_padding_of_a_cell_puts_the_caret_into_the_nearest_line() {
    for open in [false, true] {
        for line in ["верхняя", "нижняя"] {
            let (mut root, _) = bench(&table("верхняя<br>нижняя"));
            let (.., cell) = root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[0];
            if open {
                click(&mut root, cell.x0 + 300.0, cell.y0 + 12.0);
            }
            let (y, end) = if line == "верхняя" { (cell.y0 - 1.0, line.len()) } else { (cell.y1 + 1.0, "верхняя\nнижняя".len()) };
            click(&mut root, cell.x0 + 200.0, y);
            assert_eq!(focus(&root), ("верхняя\nнижняя".to_owned(), end, String::new()), "ячейка открыта: {open}, строка {line}");
        }
    }
}

#[test]
fn a_finger_adds_a_row_only_with_a_button_it_can_see() {
    let (mut root, _) = bench(GRID);
    let cell = root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[4].2;
    let below = (cell.center().x, cell.y1 + crate::ui::tokens::size::EDITOR_TABLE_CELL_PADDING + 12.0);
    tap_touch(&mut root, below.0, below.1);
    assert_eq!(text(&root), GRID, "касание пустого места под таблицей добавило строку");
    tap_touch(&mut root, cell.center().x, cell.center().y);
    tap_touch(&mut root, below.0, below.1);
    assert_ne!(text(&root), GRID, "видимая кнопка не добавила строку");
}
