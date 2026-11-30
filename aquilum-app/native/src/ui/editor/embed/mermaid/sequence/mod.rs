mod plan;
#[cfg(test)]
mod tests;

use masonry::kurbo::{Circle, Line, Point, Rect, RoundedRect, RoundedRectRadii};
use mermaid_rs_renderer::Graph;

use super::super::super::markdown::{ON_ACCENT, TEXT};
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, ink};
use super::canvas::{BODY, Canvas, FONT, LINK, Label, Pen, SMALL};
use super::{arrow, graph, hue};
use crate::i18n::t;
use crate::ui::tokens::size;
use plan::{INSET, LOOP, Plan, TAB, lead, plan, tab, words};

const NUMBER: f64 = 9.0;

fn frames(graph: &Graph, plan: &Plan, backgrounds: bool, canvas: &mut Canvas) {
    let accent = Pen::border(Tone::Accent).dashed();
    for (k, r, dividers) in &plan.frames {
        let frame = &graph.sequence_frames[*k];
        match (words(frame.kind), backgrounds) {
            (None, true) => canvas.shape(RoundedRect::from_rect(*r, size::RADIUS_XL), Some(Tone::Panel(Hue::Accent)), None),
            (Some((first, next)), false) => {
                canvas.shape(RoundedRect::from_rect(*r, size::RADIUS_XL), None, Some(accent));
                let heads = std::iter::once((r.y0, first, size::RADIUS_XL)).chain(dividers.iter().map(|y| (*y, next, 0.0)));
                for ((y, word, corner), section) in heads.zip(&frame.sections) {
                    if corner == 0.0 {
                        canvas.shape(Line::new((r.x0, y), (r.x1, y)), None, Some(accent));
                    }
                    let (word, condition) = (t(word), section.label.clone().unwrap_or_default());
                    let plate = Rect::new(r.x0, y, r.x0 + tab(&word, &condition), y + TAB);
                    canvas.shape(RoundedRect::from_rect(plate, RoundedRectRadii::new(corner, 0.0, size::RADIUS_LG, 0.0)), Some(Tone::Accent), None);
                    let mid = plate.center().y;
                    canvas.label(Label::new(Point::new(plate.x0 + lead(&word), mid), condition, FONT - 1.0, ON_ACCENT).start(0.0));
                    canvas.label(Label::new(Point::new(plate.x0 + INSET * 0.75, mid), word, FONT - 1.0, ON_ACCENT).bold().start(0.0));
                }
            }
            _ => {}
        }
    }
}

pub(super) fn draw(graph: &Graph, canvas: &mut Canvas) {
    let plan = plan(graph);
    let Some(first) = plan.columns.first() else { return };
    let column = |id: &String| graph.sequence_participants.iter().position(|p| p == id).unwrap_or(0);
    let x = |id: &String| plan.columns.get(column(id)).map_or(first.x, |c| c.x);
    frames(graph, &plan, true, canvas);
    for (k, c) in plan.columns.iter().enumerate() {
        canvas.shape(Line::new((c.x, plan.head), (c.x, plan.bottom)), None, Some(Pen::new(Tone::Role(hue(k), Look::Life), LINK * 4.0 / 3.0).dashed()));
    }
    frames(graph, &plan, false, canvas);
    for (i, (e, (y, label))) in graph.edges.iter().zip(&plan.messages).enumerate() {
        let (a, b) = (x(&e.from), x(&e.to));
        let numbered = graph.sequence_autonumber.map(|first| first + i);
        let lead = if numbered.is_some() { NUMBER + size::GAP_XS } else { 0.0 };
        let (points, text) = if e.from == e.to {
            let points = vec![Point::new(a + lead, *y), Point::new(a + LOOP, *y), Point::new(a + LOOP, y + LOOP * 0.8), Point::new(a, y + LOOP * 0.8)];
            (points, Label::block(Point::new(a + LOOP + size::GAP_LG, y + LOOP * 0.4), label, SMALL, TEXT).medium().start(label.width).backed())
        } else {
            let (dir, above) = ((b - a).signum(), label.height() / 2.0 + size::GAP_XS);
            (vec![Point::new(a + lead * dir, *y), Point::new(b, *y)], Label::block(Point::new((a + b) / 2.0, y - above), label, SMALL, TEXT).medium().backed())
        };
        arrow::message(e.style, points, (hue(column(&e.from)), hue(column(&e.to))), canvas);
        canvas.label(text);
        if let Some(number) = numbered {
            canvas.shape(Circle::new((a, *y), NUMBER), Some(Tone::Accent), None);
            canvas.label(Label::new(Point::new(a, *y), number.to_string(), FONT - 3.0, ON_ACCENT).bold());
        }
    }
    for (r, text) in &plan.notes {
        graph::note(canvas, *r, text);
    }
    for (k, c) in plan.columns.iter().enumerate() {
        let r = Rect::new(c.x - c.width / 2.0, 0.0, c.x + c.width / 2.0, plan.head);
        canvas.shape(RoundedRect::from_rect(r, size::RADIUS_XL), Some(Tone::Panel(hue(k))), None);
        canvas.label(Label::block(r.center(), &c.name, BODY, ink(hue(k))).bold());
    }
}
