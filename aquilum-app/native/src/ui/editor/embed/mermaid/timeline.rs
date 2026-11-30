use std::iter::once;

use masonry::kurbo::{Circle, Line, Point, Rect, RoundedRect};

use super::super::super::markdown::TEXT;
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, tint};
use super::canvas::{BODY, BOLD, CAPTION, Canvas, FONT, LINK, Label, Pen, Text, width, wrap};
use super::{hue, titled};
use crate::ui::tokens::size;

const WRAP: f64 = 160.0;
const STEP: f64 = 105.0;
const LEAD: f64 = 40.0;
const DOT: f64 = 5.5;
const NEAR: f64 = 10.0;
const REACH: f64 = 34.0;
const ROW: f64 = 15.0;
const PAD: f64 = 9.0;
const STEM: f64 = 2.0;

struct Event<'a> {
    period: &'a str,
    text: Option<Text>,
    tone: usize,
}

fn parse<'a>(lines: &[&'a str]) -> (Option<&'a str>, Vec<&'a str>, Vec<Event<'a>>) {
    let (title, body) = titled(lines);
    let (mut sections, mut events, mut current, mut periods) = (Vec::new(), Vec::<Event>::new(), None, 0);
    for line in body {
        if let Some(rest) = line.strip_prefix("section ") {
            sections.push(rest.trim());
            continue;
        }
        if line.starts_with("acc") {
            continue;
        }
        let mut parts = line.split(':').map(str::trim);
        let first = parts.next().unwrap_or_default();
        if !first.is_empty() {
            current = Some((first, sections.len().checked_sub(1).unwrap_or(periods)));
            periods += 1;
        }
        let Some((period, tone)) = current else { continue };
        let texts: Vec<Text> = parts.filter(|e| !e.is_empty()).map(|e| wrap(e, WRAP)).collect();
        if !first.is_empty() && texts.is_empty() {
            events.push(Event { period, text: None, tone });
        }
        for text in texts {
            match events.last_mut() {
                Some(last) if last.period == period && last.text.is_none() => last.text = Some(text),
                _ => events.push(Event { period, text: Some(text), tone }),
            }
        }
    }
    (title, sections, events)
}

pub(super) fn draw(lines: &[&str], canvas: &mut Canvas) {
    let (title, sections, events) = parse(lines);
    let Some(last) = events.len().checked_sub(1) else { return };
    let widths: Vec<f64> = events.iter().map(|e| e.text.as_ref().map_or(0.0, |t| t.width * BODY / FONT).max(width(e.period, CAPTION)) * BOLD + size::GAP_XL * 2.0).collect();
    let mut xs: Vec<f64> = Vec::with_capacity(widths.len());
    for (k, w) in widths.iter().enumerate() {
        let after = xs.last().map_or(0.0, |x| x + STEP);
        let clear = k.checked_sub(2).map_or(0.0, |j| xs[j] + (widths[j] + w) / 2.0 + size::GAP_XL);
        xs.push(after.max(clear));
    }
    let tones: Vec<Hue> = events.iter().map(|e| hue(e.tone)).collect();
    let stops: Vec<(f64, Hue)> = once((xs[0] - LEAD, tones[0])).chain(xs.iter().copied().zip(tones.iter().copied())).chain(once((xs[last] + LEAD, tones[last]))).collect();
    for w in stops.windows(2) {
        let pen = Pen::new(Tone::Ink(w[0].1), LINK * 2.0).towards((w[1].1 != w[0].1).then_some(w[1].1));
        canvas.shape(Line::new((w[0].0, 0.0), (w[1].0, 0.0)), None, Some(pen));
    }
    for (k, e) in events.iter().enumerate() {
        let (x, w, h) = (xs[k], widths[k], tones[k]);
        let rows = e.text.as_ref().map_or(0, |t| t.lines.len()) as f64;
        let tall = PAD * 2.0 + CAPTION * 1.2 + if rows > 0.0 { size::GAP_XS + rows * ROW } else { 0.0 };
        let (y0, edge, near) = if k % 2 == 0 { (-REACH - tall, -REACH, -NEAR) } else { (REACH, REACH, NEAR) };
        let card = Rect::new(x - w / 2.0, y0, x + w / 2.0, y0 + tall);
        canvas.shape(Line::new((x, edge), (x, near)), None, Some(Pen::new(Tone::Role(h, Look::Faint), STEM)));
        canvas.shape(RoundedRect::from_rect(card, size::RADIUS_2XL), Some(Tone::Role(h, Look::Plate)), None);
        canvas.shape(Circle::new((x, 0.0), DOT), Some(Tone::Role(h, Look::Ring)), None);
        let left = card.x0 + size::GAP_XL;
        canvas.label(Label::new(Point::new(left, y0 + PAD + CAPTION * 0.6), e.period, CAPTION, tint(h)).bold().start(0.0));
        if let Some(text) = &e.text {
            let top = y0 + PAD + CAPTION * 1.2 + size::GAP_XS;
            canvas.label(Label::block(Point::new(left, top + rows * ROW / 2.0), text, BODY, TEXT).bold().start(text.width * BODY / FONT));
        }
    }
    canvas.title(title, sections.iter().enumerate().map(|(i, s)| (hue(i), (*s).to_owned())).collect());
}
