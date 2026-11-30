use masonry::kurbo::{Circle, Point, Rect, RoundedRect};

use super::super::super::markdown::DIAGRAM_MUTED;
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, ink};
use super::canvas::{BODY, Canvas, LINE, Label, SMALL, width};
use super::{titled, unquote};
use crate::ui::tokens::size;

const SIZE: f64 = 360.0;
const DOT: f64 = 4.0;
const SEAM: f64 = 4.0;
const HEAD: f64 = 40.0;
const HUES: [Hue; 4] = [Hue::Idea, Hue::Accent, Hue::Info, Hue::Warning];

fn axis(rest: &str) -> [String; 2] {
    let (low, high) = rest.split_once("-->").unwrap_or((rest, ""));
    [unquote(low).to_owned(), unquote(high).to_owned()]
}

fn point(rest: &str) -> Option<(f64, f64)> {
    let inside = &rest[rest.find('[')? + 1..rest.find(']')?];
    let (x, y) = inside.split_once(',')?;
    Some((x.trim().parse::<f64>().ok()?.clamp(0.0, 1.0), y.trim().parse::<f64>().ok()?.clamp(0.0, 1.0)))
}

pub(super) fn draw(lines: &[&str], canvas: &mut Canvas) {
    let (title, body) = titled(lines);
    let (mut xs, mut ys, mut names, mut points) = ([String::new(), String::new()], [String::new(), String::new()], [""; 4], Vec::new());
    for line in body {
        if let Some(rest) = line.strip_prefix("x-axis") {
            xs = axis(rest);
        } else if let Some(rest) = line.strip_prefix("y-axis") {
            ys = axis(rest);
        } else if let Some((n, text)) = line.strip_prefix("quadrant-").and_then(|r| r.split_once(' ')) {
            if let Some(slot) = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| names.get_mut(n)) {
                *slot = unquote(text);
            }
        } else if let Some((name, rest)) = line.split_once(':') {
            points.extend(point(rest).map(|(x, y)| (unquote(name), x, y)));
        }
    }
    if points.is_empty() && names.iter().all(|n| n.is_empty()) {
        return;
    }
    let half = SIZE / 2.0;
    let cells = [(half, 0.0), (0.0, 0.0), (0.0, half), (half, half)];
    for (k, &(x, y)) in cells.iter().enumerate() {
        let cell = Rect::new(x, y, x + half, y + half).inflate(-SEAM, -SEAM);
        canvas.shape(RoundedRect::from_rect(cell, size::RADIUS_3XL), Some(Tone::Role(HUES[k], Look::Cell)), None);
        let w = width(names[k], BODY);
        canvas.label(Label::new(Point::new(cell.x0 + size::GAP_XL, cell.y0 + size::GAP_XL + LINE / 2.0), names[k], BODY, ink(HUES[k])).bold().start(w));
    }
    for (name, x, y) in &points {
        let fold = |v: f64| {
            let (start, local) = if v < 0.5 { (0.0, v * 2.0) } else { (half, v * 2.0 - 1.0) };
            start + HEAD + local * (half - HEAD - SEAM * 2.0)
        };
        let at = Point::new(x * SIZE, fold(1.0 - y));
        let cell = match (*x < 0.5, *y < 0.5) {
            (false, false) => 0,
            (true, false) => 1,
            (true, true) => 2,
            (false, true) => 3,
        };
        canvas.shape(Circle::new(at, DOT), Some(Tone::Role(HUES[cell], Look::Ring)), None);
        canvas.label(Label::new(Point::new(at.x + DOT + size::GAP_MD, at.y), *name, SMALL, DIAGRAM_MUTED).medium().start(0.0));
    }
    for (k, text) in xs.iter().enumerate() {
        canvas.label(Label::new(Point::new(half * (k as f64 + 0.5), SIZE + LINE), text.as_str(), SMALL, DIAGRAM_MUTED).medium());
    }
    for (k, text) in ys.iter().enumerate() {
        canvas.label(Label::new(Point::new(-size::GAP_LG, SIZE - half * (k as f64 + 0.5)), text.as_str(), SMALL, DIAGRAM_MUTED).medium().beside(-1.0));
    }
    canvas.title(title, Vec::new());
}
