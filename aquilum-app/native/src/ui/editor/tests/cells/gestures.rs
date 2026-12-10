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
