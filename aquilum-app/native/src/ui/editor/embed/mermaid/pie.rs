use std::f64::consts::{FRAC_PI_2, TAU};

use masonry::kurbo::{Arc, BezPath, Point, Rect, RoundedRect, Shape, Vec2};
use mermaid_rs_renderer::Graph;

use super::super::super::markdown::{DIAGRAM_MUTED, TEXT};
use super::super::tone::Tone;
use super::canvas::{Canvas, Label, Pen, width};
use super::{PALETTE, number};
use crate::i18n::{t, t_with};
use crate::ui::tokens::size;

const RADIUS: f64 = 88.0;
const HOLE: f64 = 0.74;
const SEAM: f64 = 4.0;
const CORNER: f64 = 4.0;
const MARKER: f64 = 10.0;
const KEY: f64 = 13.0;
const TOTAL: f64 = 28.0;
const ROW: f64 = 28.0;

fn sector(center: Point, (start, sweep): (f64, f64)) -> BezPath {
    let (outer, inner) = (RADIUS - CORNER, RADIUS * HOLE + CORNER);
    let at = |r: f64, a: f64| center + Vec2::from_angle(a) * r;
    let (o, i) = (CORNER / outer, CORNER / inner);
    let mut path = BezPath::new();
    path.move_to(at(outer, start + o));
    path.extend(Arc::new(center, (outer, outer), start + o, (sweep - o * 2.0).max(0.0), 0.0).append_iter(0.1));
    path.line_to(at(inner, start + sweep - i));
    path.extend(Arc::new(center, (inner, inner), start + sweep - i, -(sweep - i * 2.0).max(0.0), 0.0).append_iter(0.1));
    path.close_path();
    path
}

fn ring(center: Point) -> BezPath {
    let mut path = BezPath::new();
    for (r, sweep) in [(RADIUS, TAU), (RADIUS * HOLE, -TAU)] {
        path.move_to(center + Vec2::new(r, 0.0));
        path.extend(Arc::new(center, (r, r), 0.0, sweep, 0.0).append_iter(0.1));
        path.close_path();
    }
    path
}

fn shares(graph: &Graph) -> Vec<(String, f64)> {
    let mut items: Vec<(String, f64)> = graph.pie_slices.iter().map(|s| (s.label.clone(), f64::from(s.value))).filter(|(_, v)| *v > 0.0).collect();
    if items.len() > PALETTE.len() {
        let rest = items.split_off(PALETTE.len() - 1).into_iter().map(|(_, v)| v).sum();
        items.push((t("diagram.other"), rest));
    }
    items
}

pub(super) fn draw(graph: &Graph, room: f64, canvas: &mut Canvas) {
    let center = Point::new(RADIUS, RADIUS);
    let items = shares(graph);
    let total: f64 = items.iter().map(|(_, v)| v).sum();
    let mut angle = -FRAC_PI_2;
    for (i, (_, value)) in items.iter().enumerate() {
        let sweep = value / total * TAU;
        let tone = Tone::Solid(PALETTE[i]);
        if items.len() == 1 {
            canvas.shape(ring(center), Some(tone), None);
        } else {
            let gap = SEAM / (RADIUS * (1.0 + HOLE) / 2.0);
            canvas.shape(sector(center, (angle + gap / 2.0, sweep - gap)), Some(tone), Some(Pen::new(tone, CORNER * 2.0)));
        }
        angle += sweep;
    }
    if total > 0.0 {
        canvas.label(Label::new(center, number(total), TOTAL, TEXT).bold());
    }
    let rows: Vec<(String, String)> = items
        .iter()
        .map(|(label, value)| {
            let share = t_with("diagram.percent", &[("n", &format!("{:.0}", value / total * 100.0))]);
            (label.clone(), if graph.pie_show_data { format!("{} · {share}", number(*value)) } else { share })
        })
        .collect();
    let widest = rows.iter().map(|(a, b)| width(a, KEY) + width(b, KEY)).fold(0.0, f64::max) + MARKER + size::GAP_LG * 2.0;
    let stacked = RADIUS * 2.0 + size::GAP_3XL + widest > room;
    let (x, top) = if stacked {
        (0.0, RADIUS * 2.0 + size::GAP_3XL)
    } else {
        (RADIUS * 2.0 + size::GAP_3XL + size::GAP_XS * 2.0, center.y - (rows.len() as f64 - 1.0) * ROW / 2.0)
    };
    for (i, (label, share)) in rows.into_iter().enumerate() {
        let y = top + i as f64 * ROW;
        let marker = Rect::new(x, y - MARKER / 2.0, x + MARKER, y + MARKER / 2.0);
        canvas.shape(RoundedRect::from_rect(marker, size::RADIUS_MD).to_path(0.1), Some(Tone::Solid(PALETTE[i])), None);
        let text = marker.x1 + size::GAP_LG;
        let w = width(&label, KEY);
        canvas.label(Label::new(Point::new(text, y), label, KEY, TEXT).medium().start(w));
        let ws = width(&share, KEY);
        canvas.label(Label::new(Point::new(text + w + size::GAP_LG, y), share, KEY, DIAGRAM_MUTED).start(ws));
    }
    canvas.card(graph.pie_title.as_deref(), Vec::new());
}
