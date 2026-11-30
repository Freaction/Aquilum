use masonry::kurbo::{Circle, Point, Rect, RoundedRect, Shape, Vec2};

use super::super::super::markdown::TEXT;
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, ink, vivid};
use super::canvas::{BODY, BOLD, CAPTION, Canvas, FONT, Label, Text, width, wrap};
use super::unquote;
use crate::ui::theme;
use crate::ui::tokens::size;

const COLUMN: f64 = 170.0;
const GAP: f64 = 15.0;
const PAD: f64 = 10.0;
const INSET: Vec2 = Vec2::new(10.0, 9.0);
const HEAD: f64 = 16.0;
const DOT: f64 = 4.0;
const TAG: f64 = 16.0;
const BAR: f64 = 4.0;
const BARS: [f64; 3] = [4.0, 7.0, 10.0];
const DROP: f64 = 16.0;
const COLUMNS: [Hue; 5] = [Hue::Accent, Hue::Warning, Hue::Success, Hue::Idea, Hue::Info];
const TAGS: [Hue; 4] = [Hue::Idea, Hue::Info, Hue::Accent, Hue::Success];

struct Card {
    text: Text,
    tags: Vec<String>,
    priority: Option<(usize, Hue)>,
}

struct Column {
    title: String,
    cards: Vec<Card>,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn text(item: &str) -> &str {
    let body = item.split("@{").next().unwrap_or(item).trim();
    match (body.find(['[', '(']), body.rfind([']', ')'])) {
        (Some(a), Some(b)) if b > a => unquote(&body[a + 1..b]),
        _ => unquote(body),
    }
}

fn meta(item: &str) -> Vec<(&str, &str)> {
    let Some(at) = item.find("@{") else { return Vec::new() };
    let inner = item[at + 2..].trim_end().trim_end_matches('}');
    inner.split(',').filter_map(|pair| pair.split_once(':')).map(|(k, v)| (k.trim(), v.trim().trim_matches(['\'', '"']))).collect()
}

fn priority(value: &str) -> Option<(usize, Hue)> {
    match value.to_lowercase().as_str() {
        "very high" => Some((3, Hue::Danger)),
        "high" => Some((2, Hue::Warning)),
        "low" => Some((1, Hue::Warning)),
        "very low" => Some((0, Hue::Warning)),
        _ => None,
    }
}

fn parse(lines: &[&str]) -> Vec<Column> {
    let base = lines.iter().map(|l| indent(l)).min().unwrap_or(0);
    let mut columns: Vec<Column> = Vec::new();
    for line in lines {
        let item = line.trim();
        if indent(line) <= base {
            columns.push(Column { title: text(item).to_owned(), cards: Vec::new() });
            continue;
        }
        let Some(column) = columns.last_mut() else { continue };
        let data = meta(item);
        let get = |key: &str| data.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).filter(|v| !v.is_empty());
        let tags = [get("ticket"), get("assigned")].into_iter().flatten().map(str::to_owned).collect();
        let text = wrap(text(item), (COLUMN - PAD * 2.0 - INSET.x * 2.0) * FONT / BODY);
        column.cards.push(Card { text, tags, priority: get("priority").and_then(priority) });
    }
    columns
}

fn title(card: &Card) -> f64 {
    card.text.height() * BODY / FONT
}

fn marked(card: &Card) -> bool {
    !card.tags.is_empty() || card.priority.is_some()
}

fn tall(card: &Card) -> f64 {
    INSET.y * 2.0 + title(card) + if marked(card) { size::GAP_LG + TAG } else { 0.0 }
}

fn pill(canvas: &mut Canvas, r: Rect, text: &str, h: Hue) {
    canvas.shape(RoundedRect::from_rect(r, r.height() / 2.0), Some(Tone::Role(h, Look::Chip)), None);
    canvas.label(Label::new(r.center(), text, CAPTION, ink(h)).bold());
}

fn tagged(text: &str, x: f64, y: f64, pad: f64, tall: f64) -> Rect {
    Rect::new(x, y - tall / 2.0, x + width(text, CAPTION) * BOLD + pad * 2.0, y + tall / 2.0)
}

fn header(canvas: &mut Canvas, column: &Column, x0: f64, h: Hue) {
    let y = PAD + HEAD / 2.0;
    let dot = Circle::new((x0 + PAD + DOT, y), DOT);
    canvas.shadow(RoundedRect::from_rect(dot.bounding_box(), DOT), Vec2::ZERO, vivid(h).with_alpha(0.4), DOT * 1.5);
    canvas.shape(dot, Some(Tone::Solid(h)), None);
    let left = x0 + PAD + DOT * 2.0 + size::GAP_MD;
    canvas.label(Label::new(Point::new(left, y), column.title.as_str(), BODY, TEXT).bold().start(0.0));
    let count = column.cards.len().to_string();
    let at = left + width(&column.title, BODY) * BOLD + size::GAP_MD;
    pill(canvas, tagged(&count, at, y, size::GAP_MD, CAPTION * 1.4), &count, h);
}

fn card(canvas: &mut Canvas, card: &Card, r: Rect, h: Hue, tags: &[String]) {
    let shape = RoundedRect::from_rect(r, size::RADIUS_2XL);
    canvas.shadow(shape, Vec2::new(0.0, size::GAP_SM), theme::current().shadow_md, DROP);
    canvas.shape(shape, Some(Tone::Role(h, Look::Sheet)), None);
    let left = r.x0 + INSET.x;
    canvas.label(Label::block(Point::new(left, r.y0 + INSET.y + title(card) / 2.0), &card.text, BODY, TEXT).bold().start(card.text.width));
    if !marked(card) {
        return;
    }
    let y = r.y1 - INSET.y - TAG / 2.0;
    let mut x = left;
    for tag in &card.tags {
        let tint = TAGS[tags.iter().position(|t| t == tag).unwrap_or(0) % TAGS.len()];
        let spot = tagged(tag, x, y, size::GAP_MD + 1.0, TAG);
        pill(canvas, spot, tag, tint);
        x = spot.x1 + size::GAP_MD;
    }
    let (lit, hue) = card.priority.unwrap_or((0, Hue::Warning));
    for (i, high) in BARS.into_iter().enumerate() {
        let bar = Rect::new(x, y - high / 2.0, x + BAR, y + high / 2.0);
        canvas.shape(RoundedRect::from_rect(bar, size::RADIUS_SM), Some(if i < lit { Tone::Solid(hue) } else { Tone::Border }), None);
        x = bar.x1 + size::GAP_MD;
    }
}

pub(super) fn draw(lines: &[&str], canvas: &mut Canvas) {
    let columns = parse(lines);
    let mut tags: Vec<String> = Vec::new();
    for tag in columns.iter().flat_map(|c| &c.cards).flat_map(|k| &k.tags) {
        if !tags.contains(tag) {
            tags.push(tag.clone());
        }
    }
    for (k, column) in columns.iter().enumerate() {
        let (x0, h) = (k as f64 * (COLUMN + GAP), COLUMNS[k % COLUMNS.len()]);
        let bottom = PAD + HEAD + column.cards.iter().map(|c| PAD + tall(c)).sum::<f64>() + PAD;
        let panel = Rect::new(x0, 0.0, x0 + COLUMN, bottom);
        canvas.shape(RoundedRect::from_rect(panel, size::RADIUS_3XL), Some(Tone::Role(h, Look::Group)), None);
        header(canvas, column, x0, h);
        let mut y = PAD + HEAD + PAD;
        for item in &column.cards {
            let r = Rect::new(x0 + PAD, y, x0 + COLUMN - PAD, y + tall(item));
            card(canvas, item, r, h, &tags);
            y = r.y1 + PAD;
        }
    }
}
