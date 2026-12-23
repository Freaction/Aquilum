use super::super::adaptive::{at_width, resize};
use super::super::*;
use crate::ui::editor::resolve::{Fetch, Media, Resolver};

const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="12"><rect width="12" height="12" fill="#f00"/></svg>"##;

fn media(h: &Harness, source: &str, width: Option<f64>) -> Option<Media> {
    match h.app.embeds.as_ref().unwrap().media(source, false, width).0 {
        Fetch::Ready(media) => Some(media),
        _ => None,
    }
}

fn pixels(h: &Harness, source: &str, width: Option<f64>) -> u32 {
    media(h, source, width).and_then(|media| media.image).map_or(0, |image| image.image.width)
}

fn note(width: f64, text: &str) -> Harness {
    let mut h = at_width(width);
    std::fs::write(h.vault.path().join("схема.svg"), DRAWING).unwrap();
    let note = h.write_note("Вектор.md", text);
    h.open(note);
    h.settle();
    h
}

fn drawn(h: &mut Harness, source: &str, width: Option<f64>) -> u32 {
    assert!(h.wait_for(|h| pixels(h, source, width) > 0 && !h.app.embeds.as_ref().unwrap().busy()), "{source} не нарисован");
    h.settle();
    pixels(h, source, width)
}

#[test]
fn a_drawing_keeps_its_natural_size_and_sharpens_when_it_is_widened() {
    for width in [1000.0, 360.0] {
        let mut h = note(width, "до\n\n![](схема.svg)\n\nпосле");
        assert_eq!(drawn(&mut h, "схема.svg", None), 256);
        assert_eq!(media(&h, "схема.svg", None).unwrap().natural, (24, 12));
        h.app.set_text(&mut h.root, crop::Rope::from("до\n\n![300](схема.svg)\n\nпосле"));
        let _ = h.root.redraw();
        assert!(pixels(&h, "схема.svg", Some(300.0)) >= 256, "старая картинка видна, пока готовится новая");
        assert!(h.wait_for(|h| pixels(h, "схема.svg", None) == 512), "под 300 px нужна картинка чётче");
        h.settle();
        h.snapshot(&format!("svg-{width}.png"));
        h.app.set_text(&mut h.root, crop::Rope::from("![300|crop=0,0,25,100](схема.svg)"));
        let _ = h.root.redraw();
        assert!(h.wait_for(|h| pixels(h, "схема.svg", None) > 1000), "у четверти кадра на 300 px целая картинка в 1200 px");
    }
}

#[test]
fn a_drawing_lives_in_a_table_a_list_and_a_line_like_any_picture() {
    let inline = r#"data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20viewBox='0%200%2030%2030'%3E%3Ccircle%20cx='15'%20cy='15'%20r='15'%20fill='green'/%3E%3C/svg%3E"#;
    let mut h = note(1000.0, &format!("| а | б |\n| --- | --- |\n| ![60](схема.svg) | слово |\n\n- пункт ![40](схема.svg) дальше\n\n![120|left](схема.svg)\n\n![[схема.svg|200|right]]\n\n![]({inline})\n"));
    drawn(&mut h, "схема.svg", None);
    assert!(h.wait_for(|h| media(h, inline, None).is_some()));
    h.settle();
    h.snapshot("svg-table.png");
}

#[test]
fn copied_drawing_code_is_pasted_as_a_picture_but_stays_code_in_a_code_block() {
    let mut h = note(1000.0, "");
    h.focus_editor();
    assert!(crate::images::is_svg(DRAWING) && !crate::images::is_svg("<svg> не рисунок") && !crate::images::is_svg("текст"));
    assert!(h.app.paste_image(&mut h.root, DRAWING.as_bytes(), "image.svg"));
    h.deliver();
    let text = h.body_text();
    assert!(text.starts_with("![24](") && text.contains(".svg)"), "{text}");
    let files = |h: &Harness| std::fs::read_dir(h.vault.path().join("Files")).map_or(0, |dir| dir.count());
    assert_eq!(files(&h), 1);
    let code = "```\nкод\n```";
    h.app.set_text(&mut h.root, crop::Rope::from(code));
    let body = h.app.note_ids.as_ref().unwrap().body;
    body.edit(&mut h.root, |mut editor| crate::ui::editor::TextEditor::select_byte_range(&mut editor, 6, 6));
    assert!(!h.app.paste_image(&mut h.root, DRAWING.as_bytes(), "image.svg"));
    assert_eq!((h.body_text().as_str(), files(&h)), (code, 1), "в блоке кода ни картинки, ни лишнего файла");
}

#[test]
fn a_changed_column_keeps_the_drawing_sharp() {
    let mut h = note(360.0, "![700](схема.svg)");
    assert!(h.wait_for(|h| pixels(h, "схема.svg", None) == 768));
    resize(&mut h, 1000.0);
    assert_eq!(pixels(&h, "схема.svg", Some(700.0)), 768, "повторно рисовать нечего");
}
