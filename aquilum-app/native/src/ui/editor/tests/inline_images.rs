use std::sync::Arc;

use super::images::FakeMedia;

fn laid(text: &str, caret: Option<usize>) -> crate::ui::editor::document::Document {
    use masonry::parley::{FontContext, LayoutContext};
    let mut doc = crate::ui::editor::document::Document::new(text);
    doc.set_markdown(Some(crate::ui::editor::markdown::Fonts::new(16.0, Default::default())));
    doc.resolver = Some(Arc::new(FakeMedia));
    doc.keep = (0.0, 10_000.0);
    doc.layout(&mut FontContext::default(), &mut LayoutContext::new(), &masonry::core::StyleSet::new(16.0), Some(600.0), None, caret.map(|c| c..c));
    doc
}

fn pictures(decor: &crate::ui::editor::markdown::Decor) -> usize {
    decor.boxes.iter().filter(|b| matches!(b, crate::ui::editor::markdown::Boxed::Image { .. })).count()
}

fn widths(doc: &crate::ui::editor::document::Document) -> Vec<f32> {
    use masonry::parley::PositionedLayoutItem;
    doc.paragraph(0).layout().lines().flat_map(|line| line.items()).filter_map(|item| if let PositionedLayoutItem::InlineBox(b) = item { Some(b.width) } else { None }).collect()
}

#[test]
fn an_image_inside_a_line_is_drawn_in_place_of_its_source() {
    let cases = [("- ![[a.png|120]]", 120.0), ("> текст ![](a.png)", 300.0), ("текст ![|40](a.png) и дальше", 40.0), ("<img src=\"a.png\" width=\"150\" />", 150.0), ("[![ссылка](a.png)](https://example.com)", 300.0), ("1. ![alt](https://example.com/picture)", 300.0)];
    for (text, width) in cases {
        let doc = laid(text, None);
        assert_eq!((pictures(doc.paragraph(0).decor()), widths(&doc)), (1, vec![width]), "{text}");
        let inside = text.find("png").or_else(|| text.find("picture"));
        assert_eq!(pictures(laid(text, inside).paragraph(0).decor()), 0, "под кареткой нет исходника: {text}");
    }
    let table = laid("| a | b |\n|---|---|\n| текст ![x](a.png) | ![x](a.png) |", None);
    let cells = table.paragraphs().find_map(|p| p.embed).map(|e| e.view.decors().map(pictures).sum::<usize>());
    assert_eq!(cells, Some(1), "картинка в строке ячейки таблицы");
    let Some(crate::ui::editor::embed::View::Table(view)) = table.paragraphs().find_map(|p| p.embed).map(|e| &e.view) else { panic!("таблица не свёрстана") };
    assert!(view.cell(1, 1).unwrap().doc.paragraph(0).embed.is_some(), "картинка на всю строку ячейки не стала блоком, как в заметке");
    assert!(laid("> ![](a.png)", None).paragraph(0).embed.is_some_and(|embed| embed.x > 0.0), "картинка в цитате встаёт правее полосы");
    assert_eq!(pictures(laid("![[Заметка]] и ![[clip.mp4]]", None).paragraph(0).decor()), 0);
}
