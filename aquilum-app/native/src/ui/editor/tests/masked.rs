use masonry::app::RenderRoot;
use masonry::kurbo::Circle;

use super::support::{TAG, editor_id, focused, text};
use crate::ui::editor::TextEditor;

fn field(secret: &str, masked: bool) -> RenderRoot {
    let mut editor = TextEditor::single_line(secret).styled(|| crate::ui::style::ui_text(20.0));
    editor.mask(masked);
    focused(editor, 4000, 40)
}

fn stops(root: &RenderRoot) -> Vec<f64> {
    root.get_widget_with_tag(TAG).unwrap().inner().stops()
}

fn caret(root: &RenderRoot) -> masonry::kurbo::Rect {
    root.get_widget_with_tag(TAG).unwrap().inner().caret_box()
}

fn dots(root: &RenderRoot) -> Vec<Circle> {
    root.get_widget_with_tag(TAG).unwrap().inner().dots()
}

fn mask(root: &mut RenderRoot, masked: bool) {
    let id = editor_id(root);
    root.edit_widget(id, |mut field| TextEditor::set_masked(&mut field.downcast(), masked));
    let _ = root.redraw();
}

#[test]
fn a_masked_field_draws_one_even_dot_per_character_and_keeps_the_text() {
    let long = "длинный пароль ".repeat(20);
    let secrets = [
        ("a", 1),
        ("iiii", 4),
        ("WWWW", 4),
        ("пароль", 6),
        ("pass word", 9),
        ("  края  ", 8),
        ("fi->--ffi=>", 11),
        ("e\u{301}a\u{308}", 2),
        ("👨‍👩‍👧", 1),
        ("🙂x🙂", 3),
        ("🇷🇺", 1),
        ("שלום", 4),
        ("مرحبا", 5),
        ("abc שלום", 8),
        ("1234567890", 10),
        ("Ａ１", 2),
        ("한글", 2),
        ("中文字", 3),
        ("a\u{200d}b", 2),
        ("…—«»", 4),
        ("àéîõü", 5),
        ("~!@#$%^&*()_+", 13),
        (long.as_str(), 300),
    ];
    let step = stops(&field("a", true))[1];
    assert!(step > 4.0, "шаг между точками слишком мал: {step}");
    for (secret, count) in secrets {
        let root = field(secret, true);
        assert_eq!(text(&root), secret, "скрытие не меняет сам текст");
        let (stops, dots) = (stops(&root), dots(&root));
        assert_eq!(dots.len(), count, "точек столько же, сколько знаков, в {secret:?}");
        assert!(stops.windows(2).all(|pair| (pair[1] - pair[0] - step).abs() < 0.01), "шаг каретки выдаёт ширину знаков в {secret:?}: {stops:?}");
        assert_eq!(stops.len(), count + 1, "каретка встаёт между точками в {secret:?}: {stops:?}");
        for (dot, pair) in dots.iter().zip(stops.windows(2)) {
            assert!((dot.center.x - (pair[0] + pair[1]) / 2.0).abs() < 0.01, "точка стоит посередине между остановками каретки в {secret:?}");
            assert!((dot.center.y - caret(&root).center().y).abs() < 0.01, "точка стоит посередине строки: {dot:?}");
            assert!(dot.radius >= 1.5 && dot.radius * 2.0 < step, "точка заметна и не слипается с соседней: {dot:?}");
        }
    }
}

#[test]
fn an_empty_masked_field_has_no_dots_and_the_usual_caret() {
    let plain = caret(&field("", false));
    for secret in ["", "пароль"] {
        let root = field(secret, true);
        assert_eq!(dots(&root).len(), secret.chars().count());
        let masked = caret(&root);
        assert!((masked.y0 - plain.y0).abs() < 0.5 && (masked.height() - plain.height()).abs() < 0.5, "каретка скрытого поля {masked:?} отличается от обычной {plain:?}");
    }
}

#[test]
fn revealing_shows_the_letters_and_masking_hides_them_again() {
    let mut root = field("iiiiWWWW", true);
    let hidden = stops(&root);
    mask(&mut root, false);
    let shown = stops(&root);
    assert!(dots(&root).is_empty(), "у открытого текста точек нет");
    assert!(shown[8] - shown[7] > (shown[1] - shown[0]) * 2.0, "открытый текст набран настоящими буквами: {shown:?}");
    mask(&mut root, true);
    assert_eq!(stops(&root), hidden, "после повторного скрытия точки стоят как прежде");
    assert_eq!(text(&root), "iiiiWWWW");
}

#[test]
fn typing_and_deleting_in_a_masked_field_moves_the_caret_by_one_dot() {
    use super::support::{named, typing};
    use masonry::core::keyboard::NamedKey;
    let mut root = field("", true);
    typing(&mut root, "пар оль");
    assert_eq!((text(&root).as_str(), dots(&root).len()), ("пар оль", 7));
    named(&mut root, NamedKey::Backspace);
    named(&mut root, NamedKey::ArrowLeft);
    let (caret, stops) = (caret(&root).x0, stops(&root));
    assert_eq!((text(&root).as_str(), dots(&root).len()), ("пар ол", 6));
    assert!((caret - stops[5]).abs() < 0.01, "каретка стоит перед последней точкой: {caret} в {stops:?}");
}
