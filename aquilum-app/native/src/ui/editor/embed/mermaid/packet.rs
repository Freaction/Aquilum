use masonry::kurbo::{Point, Rect, RoundedRect};

use super::super::super::markdown::{DIAGRAM_MUTED, ON_ACCENT};
use super::super::shade::Look;
use super::super::tone::Tone;
use super::canvas::{CAPTION, Canvas, HEAD, Label};
use super::{hue, titled, unquote};
use crate::ui::tokens::size;

const BITS: usize = 32;
const MARK: usize = 4;
const CELL: f64 = 16.5;
const ROW: f64 = 54.0;
const PITCH: f64 = 62.0;
const GAP: f64 = 4.0;
const SCALE: f64 = -13.5;
const INSET: f64 = 10.0;
const NAME: f64 = 18.0;
const RANGE: f64 = 39.5;

fn field(range: &str, next: usize) -> Option<(usize, usize)> {
    let range = range.trim();
    if let Some(count) = range.strip_prefix('+') {
        let count: usize = count.trim().parse().ok()?;
        return (count > 0).then(|| (next, next + count - 1));
    }
    let (a, b) = range.split_once('-').unwrap_or((range, range));
    let (a, b): (usize, usize) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (b >= a).then_some((a, b))
}

pub(super) fn draw(lines: &[&str], canvas: &mut Canvas) {
    let (title, body) = titled(lines);
    let (mut fields, mut next) = (Vec::new(), 0);
    for (range, name) in body.iter().filter_map(|l| l.split_once(':')) {
        let Some((start, end)) = field(range, next) else { continue };
        fields.push((start, end, unquote(name)));
        next = end + 1;
    }
    if fields.is_empty() {
        return;
    }
    for bit in (0..BITS).step_by(MARK) {
        canvas.label(Label::new(Point::new(bit as f64 * CELL, SCALE), bit.to_string(), CAPTION, DIAGRAM_MUTED).mono().start(0.0));
    }
    canvas.label(Label::new(Point::new(BITS as f64 * CELL - GAP, SCALE), (BITS - 1).to_string(), CAPTION, DIAGRAM_MUTED).mono().beside(-1.0));
    for (k, &(start, end, name)) in fields.iter().enumerate() {
        let mut bit = start;
        while bit <= end {
            let row = bit / BITS;
            let last = end.min(row * BITS + BITS - 1);
            let y0 = row as f64 * PITCH;
            let r = Rect::new((bit % BITS) as f64 * CELL, y0, (last % BITS + 1) as f64 * CELL - GAP, y0 + ROW);
            canvas.shape(RoundedRect::from_rect(r, size::RADIUS_2XL), Some(Tone::Role(hue(k), Look::Solid)), None);
            let left = r.x0 + INSET;
            canvas.label(Label::new(Point::new(left, y0 + NAME), name, HEAD, ON_ACCENT).bold().start((r.width() - INSET * 2.0).max(0.0)));
            let range = if last == bit { bit.to_string() } else { format!("{bit}–{last}") };
            canvas.label(Label::new(Point::new(left, y0 + RANGE), range, CAPTION, ON_ACCENT).mono().start(0.0));
            bit = last + 1;
        }
    }
    canvas.title(title, Vec::new());
}
