mod blocks;
mod code;
mod guides;

use std::ops::{Range, RangeInclusive};

use masonry::core::render_text;
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Rect, Vec2};
use masonry::parley::{Affinity, Cursor};
use masonry::peniko::{Brush, Color};

use super::document::{Document, Embed, Fold};
use super::embed::MediaOverlay;
use super::markdown;
use super::table::Overlay;

pub(super) use code::Code;

pub type Clips = Vec<(RangeInclusive<usize>, Rect)>;

pub trait Chrome {
    fn code_button(&self, _start: usize) -> Option<(bool, bool)> {
        None
    }

    fn block_bar(&self, _painter: &mut Painter<'_>, _start: usize) {}
}

impl Chrome for () {}

pub struct Sheet<'a> {
    pub doc: &'a Document,
    pub shift: Vec2,
    pub width: f64,
    pub shown: (f64, f64),
    pub chrome: &'a dyn Chrome,
}

impl<'a> Sheet<'a> {
    fn texts(&self, range: RangeInclusive<usize>) -> impl Iterator<Item = usize> + 'a {
        let doc = self.doc;
        range.filter(move |&i| {
            let p = doc.paragraph(i);
            p.laid().is_some() && !matches!((p.fold, &p.embed), (Fold::Member, _) | (Fold::Head, Some(_)))
        })
    }

    pub fn embeds(&self, range: RangeInclusive<usize>) -> impl Iterator<Item = (usize, f64, &'a Embed)> + 'a {
        let doc = self.doc;
        doc.placed(range).filter_map(move |(i, top, _)| {
            let p = doc.paragraph(i);
            match (p.fold, p.embed) {
                (Fold::Head | Fold::Above, Some(embed)) => Some((i, top, embed)),
                _ => None,
            }
        })
    }

    pub(super) fn edges(&self, i: usize) -> (f64, f64) {
        let (left, width) = self.doc.slot(i).unwrap_or((0.0, self.width));
        (self.shift.x + left, self.shift.x + left + width)
    }

    pub fn embed_x(&self, i: usize) -> f64 {
        self.shift.x + self.doc.paragraph(i).embed.map_or(0.0, |embed| embed.x)
    }

    pub fn under(&self, painter: &mut Painter<'_>, range: RangeInclusive<usize>, palette: &[Brush]) -> Clips {
        if self.doc.markdown.is_none() {
            return Vec::new();
        }
        let clips = self.blocks(painter, *range.start(), *range.end(), palette);
        for i in self.texts(range) {
            self.backdrop(painter, i);
        }
        clips
    }

    pub fn over(&self, painter: &mut Painter<'_>, clips: &Clips, range: RangeInclusive<usize>, palette: &[Brush]) {
        for i in self.texts(range) {
            if self.doc.markdown.is_some() {
                self.marks(painter, i, palette);
            }
            let (p, origin) = (self.doc.paragraph(i), self.shift + self.doc.origin(i));
            clipped(painter, clips, i, |painter| {
                render_text(painter, Affine::translate(origin), p.layout(), palette, true);
                for (word, plain) in &p.decor().words {
                    if !self.doc.pins.contains(&(p.start + word.end)) && self.doc.resolver.as_ref().is_some_and(|resolver| resolver.misspelled(plain)) {
                        markdown::paint_wave(painter, p.layout(), word, origin);
                    }
                }
            });
        }
    }

    pub fn range(&self, painter: &mut Painter<'_>, clips: &Clips, shown: RangeInclusive<usize>, range: Range<usize>, color: Color) {
        for i in shown {
            let p = self.doc.paragraph(i);
            if p.start > range.end || p.end() < range.start {
                continue;
            }
            if p.fold == Fold::Head && p.embed.is_some() && range.start <= p.start && self.doc.folded_end(i) <= range.end {
                let right = self.edges(i).1 - p.frame.right();
                painter.fill(Rect::new(self.embed_x(i), self.shift.y + self.doc.top(i), right, self.shift.y + self.doc.bottom(i)), color).draw();
            }
            if matches!(p.fold, Fold::Head | Fold::Member) || p.laid().is_none() {
                continue;
            }
            let origin = self.shift + self.doc.origin(i);
            let layout = p.layout();
            let a = range.start.max(p.start) - p.start;
            let b = range.end.min(p.end()) - p.start;
            clipped(painter, clips, i, |painter| {
                for (bounds, _) in markdown::range_rects(layout, a, b) {
                    painter.fill(bounds + origin, color).draw();
                }
            });
            if range.end > p.end() && b == p.len as usize {
                let end = Cursor::from_byte_index(layout, p.len as usize, Affinity::Upstream).geometry(layout, 1.0);
                painter.fill(Rect::new(end.x0, end.y0, end.x0 + 8.0, end.y1) + origin, color).draw();
            }
        }
    }

    pub fn paint(&self, painter: &mut Painter<'_>, palette: &[Brush], found: impl Iterator<Item = Range<usize>>, color: Color) {
        let Some(last) = self.doc.line_count().checked_sub(1) else { return };
        let clips = self.under(painter, 0..=last, palette);
        for range in found {
            self.range(painter, &clips, 0..=last, range, color);
        }
        for (i, top, embed) in self.embeds(0..=last) {
            embed.view.paint(painter, self.embed_x(i), self.shift.y + top, palette, &Overlay { print: self.doc.print, ..Default::default() }, &MediaOverlay::default(), None);
        }
        self.over(painter, &clips, 0..=last, palette);
    }
}

pub fn clipped(painter: &mut Painter<'_>, clips: &Clips, i: usize, paint: impl FnOnce(&mut Painter<'_>)) {
    let clip = clips.iter().find(|(lines, _)| lines.contains(&i)).map(|(_, clip)| *clip);
    if let Some(clip) = clip {
        painter.push_fill_clip(clip);
    }
    paint(painter);
    if clip.is_some() {
        painter.pop_clip();
    }
}
