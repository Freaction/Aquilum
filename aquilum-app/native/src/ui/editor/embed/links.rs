use std::ops::Range;

use masonry::core::BrushIndex;
use masonry::kurbo::{Point, Rect};
use masonry::parley::Layout;

use super::super::markdown;
use super::Action;

const UNDERLINE_GAP: f64 = 2.0;

fn underline_y(layout: &Layout<BrushIndex>, line: usize) -> f64 {
    layout.get(line).map_or(0.0, |l| f64::from(l.metrics().baseline)) + UNDERLINE_GAP
}

pub(super) fn link_hits(layout: &Layout<BrushIndex>, at: Point, links: &[(Range<usize>, String)]) -> Vec<(Rect, Action, Option<f64>)> {
    let mut out = Vec::new();
    for (range, target) in links {
        for (rect, line) in markdown::range_rects(layout, range.start, range.end) {
            out.push((rect + at.to_vec2(), Action::Link { target: target.clone() }, Some(at.y + underline_y(layout, line))));
        }
    }
    out
}
