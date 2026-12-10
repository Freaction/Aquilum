use super::*;

#[test]
fn widening_a_column_and_growing_a_row_keep_the_open_cell_in_place() {
    let (mut root, _) = bench(GRID);
    let cells = centers(&mut root);
    click(&mut root, cells[0].x, cells[0].y);
    let before = cell_box(&root);
    named(&mut root, NamedKey::Tab);
    let border = (before.x1 + cell_box(&root).x0) / 2.0;
    named(&mut root, NamedKey::Tab);
    press(&mut root, Key::Named(NamedKey::Tab), Modifiers::SHIFT);
    press(&mut root, Key::Named(NamedKey::Tab), Modifiers::SHIFT);
    assert_eq!(focus(&root).0, "a");
    drag(&mut root, (border, before.center().y), (border + 100.0, before.center().y));
    let after = cell_box(&root);
    assert!((after.width() - before.width() - 100.0).abs() < 2.0, "открытая ячейка не расширилась вместе с колонкой: {before:?} → {after:?}");
    typing(&mut root, "!");
    press(&mut root, Key::Named(NamedKey::Enter), Modifiers::SHIFT);
    typing(&mut root, "ещё");
    assert!(cell_box(&root).height() > after.height() + 10.0, "строка не выросла под второй строкой ячейки");
    assert!(text(&root).starts_with("| a!<br>ещё | b |"), "{}", text(&root));
    assert!(text(&root).contains("\"cols\":[250,150]"), "{}", text(&root));
    named(&mut root, NamedKey::Escape);
    let moved = centers_after_growth(&mut root);
    assert!(moved > cells[2].y + 10.0, "строка под выросшей не сдвинулась: {} → {moved}", cells[2].y);
}

fn centers_after_growth(root: &mut RenderRoot) -> f64 {
    click(root, 60.0, 55.0);
    named(root, NamedKey::Tab);
    named(root, NamedKey::Tab);
    let y = cell_box(root).center().y;
    assert_eq!(focus(root).0, "1");
    y
}

#[test]
fn tab_outside_a_list_and_ctrl_enter_move_between_cells() {
    let (mut root, _) = entered("", true);
    typing(&mut root, "x");
    named(&mut root, NamedKey::Tab);
    typing(&mut root, "y");
    press(&mut root, Key::Named(NamedKey::Enter), command());
    typing(&mut root, "z");
    press(&mut root, Key::Named(NamedKey::Tab), Modifiers::SHIFT);
    typing(&mut root, "w");
    assert!(text(&root).starts_with("| x | by |\n| --- | --- |\n| 1w | 2z |"), "{}", text(&root));
}

#[test]
fn the_table_scrolls_sideways_to_keep_the_open_cell_in_view() {
    let (mut root, _) = bench("| a | b | c |\n| --- | --- | --- |\n| 1 | 2 | 3 |\n<!--q-table:{\"merges\":[],\"cols\":[300,300,300]}-->\nпосле");
    click(&mut root, 60.0, 55.0);
    let shown = |root: &RenderRoot| {
        let cell = cell_box(root);
        assert!(cell.x0 >= -1.0 && cell.x1 <= 601.0, "открытая ячейка за краем таблицы: {cell:?}");
    };
    for _ in 0..2 {
        named(&mut root, NamedKey::Tab);
        shown(&root);
    }
    typing(&mut root, "!");
    assert!(text(&root).starts_with("| a | b | c! |"), "{}", text(&root));
    for _ in 0..2 {
        press(&mut root, Key::Named(NamedKey::Tab), Modifiers::SHIFT);
        shown(&root);
    }
    let before = cell_box(&root);
    super::super::support::wheel(&mut root, (before.center().x, before.center().y), (-120.0, 0.0));
    let after = cell_box(&root);
    assert!((after.x0 - before.x0).abs() > 10.0 && (after.y0 - before.y0).abs() < 1.0, "открытая ячейка не поехала вместе с таблицей: {before:?} → {after:?}");
    typing(&mut root, "?");
    assert!(text(&root).starts_with("| a? | b | c! |"), "{}", text(&root));
}

const LINES: &str = "- [ ] дело и ещё<br>- раз два<br>> цитата тут<br>1. пункт<br>конец";

fn line_middles(root: &RenderRoot) -> Vec<f64> {
    let widget = root.get_widget(root.focused_widget().unwrap()).unwrap();
    let editor = widget.downcast::<TextEditor>().unwrap().inner();
    let text = editor.text();
    let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1));
    starts.map(|at| (widget.ctx().window_transform() * Point::new(0.0, editor.top_of(at).unwrap() + 10.0)).y).collect()
}

#[test]
fn a_click_on_a_closed_cell_lands_where_it_lands_in_the_open_one() {
    let opened = || {
        let (mut root, probe) = bench(&table(LINES));
        click(&mut root, 420.0, 55.0);
        let bounds = cell_box(&root);
        click(&mut root, bounds.x0 + 200.0, bounds.y1 - 6.0);
        assert_eq!(focus(&root).1, LINES.replace("<br>", "\n").len(), "каретка не встала в последнюю строку");
        probe.seen();
        (root, probe)
    };
    let (root, _) = opened();
    let (x0, middles) = (cell_box(&root).x0, line_middles(&root));
    for y in &middles[..middles.len() - 1] {
        for x in [80.0, 190.0] {
            let point = (x0 + x, *y);
            let (mut open, probe) = opened();
            click(&mut open, point.0, point.1);
            let (mut closed, _) = bench(&table(LINES));
            click(&mut closed, point.0, point.1);
            assert!(in_cell(&closed), "щелчок {point:?} не открыл ячейку");
            assert_eq!(focus(&closed), focus(&open), "щелчок {point:?}");
            assert!(probe.seen().is_empty());
        }
    }
}

#[test]
fn an_open_cell_stands_exactly_where_the_closed_one_is_drawn() {
    let (mut root, _) = bench("| - [ ] дело и ещё несколько слов<br>- [ ] вторая<br>- [ ] третья | заголовок |\n| --- | --- |\n| текст | 2 |\n| x | y |\n\nпосле");
    let rects = |root: &RenderRoot| root.get_widget(editor_id(root)).unwrap().downcast::<TextEditor>().unwrap().inner().cell_rects();
    let (mut ragged_x, mut ragged_y) = (false, false);
    for cell in 0..rects(&root).len() {
        let (r, c, rect) = rects(&root)[cell];
        click(&mut root, rect.x1 - 2.0, rect.y1 - 2.0);
        assert!(in_cell(&root), "ячейка {r},{c} не открылась");
        let (_, _, closed) = rects(&root)[cell];
        let open = root.get_widget(root.focused_widget().unwrap()).unwrap().ctx().window_transform() * Point::new(crate::ui::tokens::size::CARET_WIDTH, 0.0);
        assert!((open - closed.origin()).hypot() < 0.01, "открытая ячейка {r},{c} стоит в {open:?}, закрытая рисуется в {:?}", closed.origin());
        ragged_x |= closed.x0.fract() != 0.0;
        ragged_y |= closed.y0.fract() != 0.0;
    }
    assert!(ragged_x && ragged_y, "в таблице нет дробных координат, проверка ничего не ловит");
}
