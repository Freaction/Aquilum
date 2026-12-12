use masonry::core::StyleSet;
use masonry::parley::{Alignment, FontContext, LayoutContext};

use super::Document;
use crate::ui::editor::markdown::{self, Fonts};

const WIDTH: f64 = 300.0;

fn cell(text: &str, align: Alignment, widths: &[Option<f32>]) -> Document {
    let mut doc = Document::cell(text, Fonts::new(16.0, Default::default()), None, align, false);
    let (mut fcx, mut lcx) = (FontContext::default(), LayoutContext::new());
    for width in widths {
        doc.layout(&mut fcx, &mut lcx, &StyleSet::new(16.0), *width, None, None);
    }
    doc
}

fn px(x: f64) -> i64 {
    (x * 100.0).round() as i64
}

fn xs(doc: &Document, i: usize, shift: f64) -> Vec<i64> {
    let p = doc.paragraph(i);
    (0..=p.len as usize).filter(|&at| doc.line(i).is_char_boundary(at)).map(|at| px(doc.origin(i).x + markdown::x_at(p.layout(), at) + shift)).collect()
}

fn shape(doc: &Document) -> Vec<Vec<i64>> {
    (0..doc.line_count()).map(|i| xs(doc, i, 0.0).into_iter().chain([px(doc.origin(i).y)]).collect()).collect()
}

#[test]
fn a_cell_keeps_its_alignment_when_its_width_changes() {
    let text = "По центру\n- [ ] задача и ещё слова\n> цитата";
    for align in [Alignment::Start, Alignment::Center, Alignment::End] {
        let direct = shape(&cell(text, align, &[Some(200.0)]));
        for widths in [&[None, Some(200.0)][..], &[Some(90.0), Some(200.0)], &[Some(200.0), Some(90.0), Some(200.0)]] {
            assert_eq!(shape(&cell(text, align, widths)), direct, "{align:?} после ширин {widths:?}");
        }
    }
    let [start, center, end] = [Alignment::Start, Alignment::Center, Alignment::End].map(|align| shape(&cell(text, align, &[Some(200.0)])));
    assert!(start != center && center != end, "выравнивание ничего не меняет");
}

#[test]
fn lists_quotes_and_callouts_move_as_one_piece_in_an_aligned_cell() {
    let text = "> цитата\n> вторая строка цитаты\nтекст\n- пункт\n  - вложенный пункт\n- [ ] задача\nещё\n> [!tip] Совет\n> текст выноски\n```\nкод\n```";
    let start = cell(text, Alignment::Start, &[Some(WIDTH as f32)]);
    let extent = |i: usize| start.origin(i).x + f64::from(start.paragraph(i).layout().width()) + start.view(i).right();
    for (align, share) in [(Alignment::Center, 0.5), (Alignment::End, 1.0)] {
        let aligned = cell(text, align, &[Some(WIDTH as f32)]);
        for group in [0..2, 3..6, 7..12] {
            let wide = group.clone().map(extent).fold(0.0, f64::max);
            let shift = (WIDTH - wide) * share;
            assert!(shift > 20.0, "блок {group:?} занимает всю ширину, проверка ничего не ловит");
            for i in group {
                assert_eq!(xs(&aligned, i, 0.0), xs(&start, i, shift), "{align:?}: строка {i} не сдвинулась вместе с блоком");
                assert_eq!(aligned.slot(i).map(|(left, width)| (px(left), px(width))), Some((px(shift), px(wide))), "{align:?}: рамка строки {i}");
            }
        }
        for i in [2, 6] {
            let (line, free) = (xs(&aligned, i, 0.0), xs(&start, i, 0.0));
            let slack = px(WIDTH) - (free[free.len() - 1] - free[0]);
            assert!((line[0] - (slack as f64 * share) as i64).abs() <= 1, "{align:?}: обычная строка {i} выровнена не построчно: {line:?}");
            assert_eq!(aligned.slot(i).map(|(left, width)| (px(left), px(width))), Some((0, px(WIDTH))));
        }
    }
    assert!((0..start.line_count()).all(|i| start.slot(i).is_none()), "в ячейке без выравнивания рамок нет");
}
