use masonry::core::BrushIndex;
use masonry::parley::{Alignment, Layout};

use super::markdown::parse;
use super::model::{Align, DEFAULT_COL, Range2, Table};
use super::view::{Laid, TableView, Typeset, letters};
use crate::ui::editor::document::Document;

pub(super) struct Blank;

impl Typeset for Blank {
    fn label(&mut self, _: &str) -> Layout<BrushIndex> {
        Layout::default()
    }

    fn cell(&mut self, text: &str, _: Alignment) -> Laid {
        (Document::new(text), None)
    }

    fn fit(&mut self, _: &mut Document, _: Option<f64>) {}
}

pub(super) fn table(text: &str) -> Table {
    parse(&text.split('\n').collect::<Vec<_>>()).unwrap()
}

pub(super) fn blank_view(table: &Table) -> TableView {
    table.layout(500.0, None, false, &mut Blank)
}

#[test]
fn round_trips_merges_and_metadata() {
    let source = "| Этап |  | Срок |\n| --- | :---: | ---: |\n| Backend |  | 12.08 |\n| ^^ | ^^ | 14.08 |\n<!--q-table:{\"merges\":[[1,0,2,1]],\"rows\":[40,52,52],\"cols\":[80,120,60]}-->";
    let t = table(source);
    assert_eq!(t.value(2, 1), "Backend");
    assert_eq!(t.aligns, [None, Some(Align::Center), Some(Align::Right)]);
    assert!(t.explicit);
    assert_eq!(t.serialize(), source);
}

#[test]
fn legacy_spans_are_inferred() {
    let t = table("| a | b |\n| --- | --- |\n| x |  |\n| ^^ | ^^ |");
    assert_eq!(t.merges, [Range2 { top: 1, left: 0, bottom: 2, right: 1 }]);
}

#[test]
fn edits_sanitize_and_structure_ops_keep_merges() {
    let mut t = table("| a | b | c |\n| --- | --- | --- |\n| 1 | 2 | 3 |\n| 4 | 5 | 6 |");
    t.set(1, 1, "x|y\n");
    assert_eq!(t.value(1, 1), "x|y\n");
    assert!(t.merge(Range2::span((1, 0), (2, 1))));
    assert_eq!(t.value(2, 1), "1");
    t.add_col();
    assert_eq!(t.cols(), 4);
    assert!(t.move_cols(3, 3, 0));
    assert_eq!(t.merges[0].left, 1);
    assert!(t.delete_row(2));
    assert_eq!(t.merges, [Range2 { top: 1, left: 1, bottom: 1, right: 2 }]);
    assert!(t.unmerge(1, 1));
    assert_eq!(letters(27), "AB");
}

#[test]
fn a_table_without_saved_widths_fills_the_column() {
    let view = blank_view(&table("| a | b |\n| --- | --- |\n| 1 | 2 |"));
    let widths = view.widths();
    assert!(widths[0] == widths[1] && widths[0] > DEFAULT_COL, "{widths:?}");
    assert!((view.layout_w - view.scroll_w).abs() < 0.5, "таблица {} при колонке {}", view.layout_w, view.scroll_w);
    assert_eq!(view.max_scroll(), 0.0);
    assert_eq!(view.edge(), view.layout_w);
}

#[test]
fn the_last_border_stays_visible_when_a_wide_embed_scrolls_to_its_end() {
    let view = blank_view(&table(&format!("|{}\n|{}\n|{}", " a |".repeat(10), " --- |".repeat(10), " 1 |".repeat(10))));
    let end = view.max_scroll();
    assert!(end > 0.0);
    assert!(view.range_rect(Range2::span((0, 9), (0, 9)), end).x1 < view.scroll_w);
}

#[test]
fn borders_are_found_where_they_are_painted_after_the_table_narrows() {
    use super::view::{Hit, Line};
    use masonry::kurbo::Point;
    let wide = table("| a | b | c | d |\n| --- | --- | --- | --- |\n| 1 | 2 | 3 | 4 |\n<!--q-table:{\"merges\":[],\"cols\":[300,300,300,300]}-->");
    let scroll = wide.layout(500.0, None, false, &mut Blank).max_scroll();
    let mut narrow = wide.clone();
    narrow.widths = vec![300.0, 300.0, 36.0, 36.0];
    let view = narrow.layout(500.0, None, false, &mut Blank);
    assert!(view.max_scroll() < scroll);
    let painted = view.border_line(Hit::ColumnBorder(0), view.max_scroll());
    assert_eq!(view.border_line(Hit::ColumnBorder(0), scroll), painted);
    let Line::Col(x, _) = painted else { panic!("нет линии границы") };
    assert_eq!(view.hit(Point::new(x, 60.0), scroll, crate::ui::keymap::gesture::GRIP), Hit::ColumnBorder(0));
}

#[test]
fn a_printed_table_takes_the_whole_page_and_keeps_its_proportions() {
    let span = |view: &TableView, page: f64| {
        let row = view.range_rect(Range2::span((0, 0), (0, view.model.cols() - 1)), 0.0);
        assert!(row.x0 < 3.0 && row.x1 < page && page - row.x1 < 1.5, "таблица заняла {row:?} на листе {page}");
        assert!(view.bar_track().is_none(), "у таблицы на листе осталась полоса прокрутки");
        row.width()
    };
    for widths in [vec![60.0, 120.0], vec![100.0, 200.0, 150.0], vec![400.0, 800.0], vec![90.0; 12], vec![333.0, 71.0, 97.0]] {
        let mut sized = Table::empty(widths.len(), 2);
        (sized.widths, sized.explicit) = (widths.clone(), true);
        let total: f64 = widths.iter().sum();
        for page in [500.0, 686.0, 701.3] {
            let view = sized.layout(page, None, true, &mut Blank);
            let scale = span(&view, page) / total;
            assert!(view.widths().iter().zip(&widths).all(|(now, was)| (now - was * scale).abs() < 1e-6), "{widths:?} стала {:?}", view.widths());
        }
        assert_eq!(blank_view(&sized).widths(), widths, "на экране ширина столбцов изменилась");
    }
    span(&table("| a | b |\n| --- | --- |\n| 1 | 2 |").layout(686.0, None, true, &mut Blank), 686.0);
}

#[test]
fn the_scrollbar_stands_apart_from_the_add_row_button_and_is_taken_from_the_whole_gap_around_it() {
    use super::view::Hit;
    use masonry::kurbo::Point;
    let view = blank_view(&table(&format!("|{}\n|{}\n|{}", " a |".repeat(10), " --- |".repeat(10), " 1 |".repeat(10))));
    let track = view.bar_track().unwrap();
    for scroll in [0.0, view.max_scroll() / 2.0, view.max_scroll()] {
        let at = |x: f64, y: f64| view.hit(Point::new(x, y), scroll, crate::ui::keymap::gesture::GRIP);
        let x = (0..500).map(f64::from).find(|x| at(*x, track.center().y) == Hit::Thumb).unwrap() + 10.0;
        let add = (0..).map(|y| track.y0 - f64::from(y)).find(|y| at(x, *y) == Hit::AddRow).unwrap();
        assert!(track.y0 - add >= 4.0, "между кнопкой и полосой {}", track.y0 - add);
        let grab = (0..).map(|y| add + 1.0 + f64::from(y)).take_while(|y| *y < track.y1 + 4.0).inspect(|y| assert_eq!(at(x, *y), Hit::Thumb, "ползунок не взялся на высоте {y}")).count();
        assert!(grab >= 20, "ползунок берётся на высоте {grab}");
    }
    assert!(!matches!(view.hit(Point::new(track.x1 - 2.0, track.y0 - 2.0), 0.0, 0.0), Hit::Bar | Hit::Thumb | Hit::AddRow), "пустой отступ листает таблицу");
}
