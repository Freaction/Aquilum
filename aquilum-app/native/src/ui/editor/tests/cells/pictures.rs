use super::*;
use crate::ui::editor::tests::images::editor_with_images;
use crate::ui::editor::tests::support::focused as mounted;

const PICTURE: &str = "![100](значок.png)";

fn closed(value: &str) -> (RenderRoot, Rect) {
    let root = mounted(editor_with_images(&table(value)), 600, 600);
    let (.., cell) = root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[0];
    (root, cell)
}

fn picture(root: &RenderRoot) -> Point {
    let editor = focused(root).unwrap();
    let grip = editor.image_grip().expect("картинка не выбрана").center();
    root.get_widget(root.focused_widget().unwrap()).unwrap().ctx().window_transform() * grip
}

fn valid(root: &RenderRoot) {
    let editor = focused(root).unwrap();
    let (_, text, caret, anchor) = editor.surrounding(None);
    assert!(text.is_char_boundary(caret) && text.is_char_boundary(anchor), "каретка {caret} внутри буквы: {text}");
}

#[test]
fn the_first_click_on_a_picture_in_a_cell_selects_it() {
    for touch in [false, true] {
        let (mut root, cell) = closed(PICTURE);
        let at = cell.origin() + masonry::kurbo::Vec2::new(cell.width() / 2.0, cell.height() / 2.0);
        if touch { tap_touch(&mut root, at.x, at.y) } else { click(&mut root, at.x, at.y) }
        assert!(in_cell(&root), "ячейка не открылась");
        assert!(focused(&root).unwrap().image_selected(), "касание {touch}: картинка не выбрана");
        assert!(!focused(&root).unwrap().caret_shown(), "касание {touch}: на картинке мигает каретка");
        assert_eq!(cell_value(&root), PICTURE);
        named(&mut root, NamedKey::Delete);
        assert_eq!(cell_value(&root), "", "касание {touch}: выбранная картинка не удалилась");
    }
}

#[test]
fn a_picture_with_a_russian_name_is_resized_in_a_cell_with_the_caret_anywhere() {
    for caret in (0..=PICTURE.len()).filter(|&at| PICTURE.is_char_boundary(at)) {
        for by in [-60.0, 40.0] {
            let (mut root, cell) = closed(PICTURE);
            click(&mut root, cell.center().x, cell.center().y);
            let grip = picture(&root);
            root.edit_widget(root.focused_widget().unwrap(), |mut editor| TextEditor::select_byte_range(&mut editor.downcast(), caret, caret));
            drag(&mut root, (grip.x, grip.y), (grip.x + by, grip.y));
            assert_ne!(cell_value(&root), PICTURE, "размер не изменился");
            assert!(focused(&root).unwrap().image_selected(), "после изменения размера картинка потеряла выбор");
            valid(&root);
            command_key(&mut root, "z");
            assert_eq!(cell_value(&root), PICTURE);
            valid(&root);
        }
    }
}

#[test]
fn a_tap_on_a_half_hidden_picture_brings_its_cell_into_view() {
    for value in ["текст", PICTURE] {
        let source = format!("| a | {value} | c |\n| --- | --- | --- |\n| 1 | 2 | 3 |\n<!--q-table:{{\"merges\":[],\"cols\":[200,200,200]}}-->\n");
        let mut root = mounted(editor_with_images(&source), 360, 600);
        let (.., cell) = root.get_widget_with_tag(TAG).unwrap().inner().cell_rects()[1];
        assert!(cell.x0 < 340.0 && cell.x1 > 360.0, "ячейка видна целиком: {cell:?}");
        tap_touch(&mut root, cell.x0 + 20.0, cell.y0 + 12.0);
        let shown = cell_box(&root);
        assert!(shown.x1 <= 360.0, "{value}: открытая ячейка осталась за краем: {shown:?}");
    }
}

#[test]
fn the_pointer_over_a_picture_is_the_same_in_a_closed_cell_and_in_a_note() {
    let (mut root, cell) = closed(PICTURE);
    let mut icon = |x: f64, y: f64| {
        root.handle_pointer_event(moved(MOUSE, pointer_at(x, y, 1.0)));
        root.cursor_icon()
    };
    assert_eq!(icon(cell.center().x, cell.center().y), masonry::core::CursorIcon::Default);
    assert_eq!(icon(cell.x0 + 4.0, cell.center().y), masonry::core::CursorIcon::Text);
}
