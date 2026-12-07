use masonry::parley::{FontContext, LayoutContext};

use super::layout::lines as laid_lines;
use super::{Item, dash_width, layout_blocks, text_layout};
use crate::reader::tests::{book_file, fb2, settings};
use crate::reader::{Book, flow};

#[test]
fn a_chapter_laid_out_in_parallel_matches_one_laid_out_block_by_block() {
    let (_dir, file) = book_file(fb2("Государственное благоустройство достопримечательностей неудовлетворительно характеризуется высокопоставленными представителями администрации."));
    let book = Book::open(&file).unwrap();
    let blocks = flow::blocks(book.document(0).unwrap());
    let settings = settings(18.0, false);
    let (mut fcx, mut lcx) = (FontContext::new(), LayoutContext::new());
    let items = layout_blocks(&blocks, &mut |_| None, &mut fcx, &mut lcx, &settings, 300.0, 800.0);
    let dash = dash_width(&mut fcx, &mut lcx, &settings);
    assert_eq!(items.len(), blocks.len());
    let mut hyphenated = 0;
    for (block, item) in blocks.iter().zip(&items) {
        let Item::Text { lines, breaks, x, .. } = item else { continue };
        let (layout, expected, indent) = text_layout(block, &mut fcx, &mut lcx, &settings, 300.0, dash).unwrap();
        assert_eq!((lines, breaks, x), (&laid_lines(&layout), &expected, &indent));
        assert!(lines.windows(2).all(|pair| pair[0].bottom <= pair[1].top), "строки абзаца налезают друг на друга: {lines:?}");
        hyphenated += usize::from(breaks.iter().any(|b| b.1 == '-'));
    }
    assert!(hyphenated > 10, "в примере почти нет переносов в конце строки: {hyphenated}");
}

#[test]
fn a_narrow_page_reads_in_one_column_and_only_a_wide_one_in_two() {
    let columns = |width, height, scrolled| super::geometry(masonry::kurbo::Size::new(width, height), &settings(18.0, scrolled), 650.0).columns;
    assert_eq!(columns(1900.0, 900.0, false), 2, "на весь экран — разворот");
    assert_eq!(columns(800.0, 600.0, false), 1, "вкладка между панелями разбилась на две колонки по 30 знаков");
    assert_eq!(columns(700.0, 900.0, false), 1, "портрет");
    assert_eq!(columns(1900.0, 900.0, true), 1, "прокрутка");
}

#[test]
fn full_width_stretches_the_text_over_the_whole_page() {
    let view = masonry::kurbo::Size::new(1900.0, 900.0);
    for scrolled in [false, true] {
        let normal = super::geometry(view, &settings(18.0, scrolled), 650.0);
        let full = super::geometry(view, &super::Settings { wide: true, ..settings(18.0, scrolled) }, 650.0);
        assert_eq!(full.columns, normal.columns, "ширина поменяла число колонок");
        assert!(full.size > normal.size + 400.0, "на всю ширину текст не растянулся: {} против {}", full.size, normal.size);
    }
}
