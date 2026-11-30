use masonry::kurbo::{Line, Point, Rect, RoundedRect, RoundedRectRadii};

use super::super::super::markdown::{ON_ACCENT, TEXT};
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, tint};
use super::canvas::{BORDER, Canvas, HEAD, Label, Pen, SMALL, Text, clean, width};
use super::scene::Placed;
use crate::ui::tokens::size;

const PAD: f64 = 8.0;
const NAME: f64 = 16.0;
const KIND: f64 = 9.0;
const KIND_LINE: f64 = 12.0;
const ROW: f64 = 18.0;
const GAP: f64 = 3.0;
const MONO: f64 = 0.6;

fn parts(lines: &[String]) -> (Vec<&str>, Vec<Vec<&str>>) {
    let mut groups = lines.split(|l| l.trim() == "---");
    let head = groups.next().unwrap_or_default().iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let body = groups.map(|g| g.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>()).filter(|g| !g.is_empty()).collect();
    (head, body)
}

fn kind(line: &str) -> bool {
    line.starts_with("<<") || line.starts_with('«')
}

fn split(line: &str) -> (String, Option<String>) {
    let line = clean(line);
    match (line.find(':'), line.find(char::is_whitespace)) {
        (Some(i), _) => (line[..i].trim_end().to_owned(), Some(format!(": {}", line[i + 1..].trim()))),
        (None, Some(i)) if line.split_whitespace().count() == 2 && line.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ' ') => (line[..i].to_owned(), Some(line[i..].trim().to_owned())),
        _ => (line, None),
    }
}

fn mono(text: &str) -> f64 {
    text.chars().count() as f64 * SMALL * MONO
}

fn top(head: &[&str]) -> f64 {
    PAD * 2.0 + head.iter().map(|l| if kind(l) { KIND_LINE } else { NAME }).sum::<f64>()
}

pub(super) fn size(label: &Text) -> (f64, f64) {
    let (head, body) = parts(&label.lines);
    let names = head.iter().map(|l| width(&clean(l), HEAD) * 1.1);
    let rows = body.iter().flatten().map(|l| match split(l) {
        (name, Some(kind)) => mono(&name) + size::GAP_LG + mono(&kind),
        (name, None) => mono(&name),
    });
    let wide = names.chain(rows).fold(0.0, f64::max) + size::GAP_XL * 2.0;
    let tall = top(&head) + body.iter().map(|g| PAD * 2.0 + g.len() as f64 * ROW - GAP).sum::<f64>() + BORDER * 2.0;
    (wide, tall)
}

pub(super) fn draw(n: &Placed, h: Hue, canvas: &mut Canvas) {
    let r = n.rect;
    let (head, body) = parts(&n.label.lines);
    let radius = size::RADIUS_2XL;
    canvas.shape(RoundedRect::from_rect(r, radius), Some(Tone::Role(h, Look::Tile)), None);
    let inner = r.inflate(-BORDER, -BORDER);
    let bottom = inner.y0 + top(&head);
    let corner = RoundedRectRadii::new(radius - BORDER, radius - BORDER, 0.0, 0.0);
    canvas.shape(RoundedRect::from_rect(Rect::new(inner.x0, inner.y0, inner.x1, bottom), corner), Some(Tone::Role(h, Look::Head)), None);
    let mut y = inner.y0 + PAD;
    for line in &head {
        let (tall, label) = match kind(line) {
            true => (KIND_LINE, Label::new(Point::ZERO, clean(line).replace('<', "«").replace('>', "»").replace("««", "«").replace("»»", "»"), KIND, ON_ACCENT).medium()),
            false => (NAME, Label::new(Point::ZERO, clean(line), HEAD, ON_ACCENT).bold()),
        };
        canvas.label(Label { at: Point::new(r.center().x, y + tall / 2.0), ..label });
        y += tall;
    }
    y = bottom;
    for group in &body {
        canvas.shape(Line::new((inner.x0, y), (inner.x1, y)), None, Some(Pen::border(Tone::Role(h, Look::Seam))));
        y += PAD;
        for line in group {
            let at = Point::new(inner.x0 + size::GAP_XL, y + (ROW - GAP) / 2.0);
            let (name, kind) = split(line);
            let w = mono(&name);
            canvas.label(Label::new(at, name, SMALL, TEXT).mono().start(w));
            if let Some(kind) = kind {
                let wk = mono(&kind);
                canvas.label(Label::new(at + (w + size::GAP_LG, 0.0), kind, SMALL, tint(h)).mono().start(wk));
            }
            y += ROW;
        }
        y += PAD - GAP;
    }
}
