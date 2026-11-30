use masonry::kurbo::{Circle, Point};

use super::super::super::markdown::{DIAGRAM_MUTED, TEXT};
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, tint};
use super::canvas::{BOLD, Canvas, FONT, LINK, Label, Pen, SMALL, Text, wrap};
use super::spline::{joined, spline};
use super::{titled, unquote};
use crate::ui::tokens::size;

const WRAP: f64 = 140.0;
const STEP: f64 = 92.0;
const WIDEST: f64 = 240.0;
const TOP: f64 = 51.5;
const LEVEL: f64 = 40.0;
const FACE: f64 = 9.5;
const FLOOR: f64 = 20.0;
const RING: f64 = 3.0;

struct Step {
    name: Text,
    score: u8,
    section: Option<usize>,
}

fn mood(score: u8) -> Hue {
    match score {
        4.. => Hue::Success,
        3 => Hue::Warning,
        _ => Hue::Danger,
    }
}

pub(super) fn draw(lines: &[&str], canvas: &mut Canvas) {
    let (title, body) = titled(lines);
    let (mut sections, mut steps) = (Vec::new(), Vec::<Step>::new());
    for line in body {
        if let Some(rest) = line.strip_prefix("section ") {
            sections.push(unquote(rest));
        } else if let Some((name, rest)) = line.split_once(':') {
            let score = rest.split(':').next().unwrap_or_default().trim().parse::<u8>().unwrap_or(3).clamp(1, 5);
            steps.push(Step { name: wrap(unquote(name), WRAP), score, section: sections.len().checked_sub(1) });
        }
    }
    if steps.is_empty() {
        return;
    }
    let natural: Vec<f64> = steps.iter().map(|s| (s.name.width * SMALL / FONT * BOLD + size::GAP_2XL).max(STEP)).collect();
    let extra = ((canvas.room() - natural.iter().sum::<f64>()) / natural.len() as f64).max(0.0);
    let mut right = 0.0;
    let xs: Vec<f64> = natural
        .iter()
        .map(|&w| {
            let w = (w + extra).min(w.max(WIDEST));
            right += w;
            right - w / 2.0
        })
        .collect();
    for (k, name) in sections.iter().enumerate() {
        let cols: Vec<f64> = steps.iter().zip(&xs).filter(|(s, _)| s.section == Some(k)).map(|(_, &x)| x).collect();
        if let (Some(a), Some(b)) = (cols.first(), cols.last()) {
            canvas.label(Label::new(Point::new((a + b) / 2.0, 0.0), *name, SMALL, DIAGRAM_MUTED).bold());
        }
    }
    let faces: Vec<Point> = steps.iter().zip(&xs).map(|(s, &x)| Point::new(x, TOP + f64::from(5 - s.score) * LEVEL)).collect();
    let bottom = TOP + LEVEL * 4.0 + FLOOR;
    let curves = spline(&faces, false);
    if let (Some(a), Some(b)) = (curves.first(), curves.last()) {
        let mut area = joined(&curves);
        area.line_to((b.p3.x, bottom));
        area.line_to((a.p0.x, bottom));
        area.close_path();
        canvas.shape(area, Some(Tone::Role(Hue::Success, Look::Area)), None);
    }
    for (k, curve) in curves.into_iter().enumerate() {
        let (a, b) = (mood(steps[k].score), mood(steps[k + 1].score));
        canvas.shape(joined(&[curve]), None, Some(Pen::new(Tone::Ink(a), LINK * 2.0).towards((a != b).then_some(b))));
    }
    for (k, s) in steps.iter().enumerate() {
        let h = mood(s.score);
        canvas.shape(Circle::new(faces[k], FACE), Some(Tone::Role(h, Look::Tile)), Some(Pen::new(Tone::Role(h, Look::Tile), RING)));
        canvas.label(Label::new(faces[k], s.score.to_string(), SMALL, tint(h)).bold());
        let rows = s.name.lines.len() as f64;
        canvas.label(Label::block(Point::new(xs[k], bottom + size::GAP_XL + rows * SMALL * 0.75), &s.name, SMALL, TEXT).medium());
    }
    canvas.title(title, Vec::new());
}
