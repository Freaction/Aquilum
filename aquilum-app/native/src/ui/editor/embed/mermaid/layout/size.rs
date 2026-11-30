use masonry::kurbo::Point;
use mermaid_rs_renderer::NodeShape;

use super::super::canvas::{BODY, CAPTION, FONT, Text, chip_rect, wrap};
use crate::ui::tokens::size;

const WRAP: f64 = 200.0;
const CHIP_WRAP: f64 = 160.0;
const MARKER: f64 = 14.0;
const BAR: (f64, f64) = (72.0, 8.0);
const WIDE: f64 = 120.0;

pub(super) fn text(label: &str) -> Text {
    wrap(label, WRAP)
}

pub(super) fn chip(label: &str) -> (Text, (f64, f64)) {
    let block = wrap(label, CHIP_WRAP);
    let r = chip_rect(Point::ZERO, &block);
    (block, (r.width(), r.height()))
}

pub(super) fn leaf(label: &Text) -> (f64, f64) {
    (label.width * CAPTION / FONT + size::GAP_LG + size::GAP_XL, label.height() * CAPTION / FONT + size::GAP_SM)
}

pub(super) fn node(shape: NodeShape, label: &Text, across: bool) -> (f64, f64) {
    let k = BODY / FONT;
    let (tw, th) = (label.width * k, label.height() * k);
    let pad = size::GAP_3XL;
    let empty = label.lines.iter().all(|line| line.trim().is_empty());
    match shape {
        _ if label.lines.iter().any(|line| line.trim() == "---") => super::super::class::size(label),
        NodeShape::Circle | NodeShape::DoubleCircle if empty => (MARKER, MARKER),
        NodeShape::Circle | NodeShape::DoubleCircle => {
            let d = tw.hypot(th) + size::GAP_2XL;
            (d, d)
        }
        NodeShape::Diamond => (tw + pad * 2.5, th + pad * 2.0 + (tw - WIDE).max(0.0) * 0.3),
        NodeShape::ForkJoin if across => (BAR.1, BAR.0),
        NodeShape::ForkJoin => BAR,
        NodeShape::Text => (label.width, label.height()),
        NodeShape::Stadium | NodeShape::Hexagon => (tw + pad * 2.0, th + size::GAP_XL + 2.0),
        NodeShape::Cylinder => (tw + pad * 2.0, th + pad * 1.5),
        NodeShape::Parallelogram | NodeShape::ParallelogramAlt | NodeShape::Trapezoid | NodeShape::TrapezoidAlt | NodeShape::Asymmetric => (tw + th + pad * 2.0, th + pad),
        _ => ((tw + pad * 2.0).max(WIDE), th + pad),
    }
}
