use std::ops::Range;

use masonry::core::BrushIndex;
use masonry::kurbo::{Point, Rect, Vec2};
use masonry::parley::{Affinity, Layout};

use super::super::caret;
use super::super::markdown::{Decor, Frame, Link};
use super::{Document, Fold};

impl Document {
    pub fn height(&self) -> f64 {
        self.above + self.heights.total() + self.below
    }

    pub fn top(&self, index: usize) -> f64 {
        self.above + self.heights.top(index)
    }

    pub fn bottom(&self, index: usize) -> f64 {
        self.top(index) + self.heights.get(index)
    }

    pub fn line(&self, line: usize) -> &str {
        &self.text[self.lines.range(line)]
    }

    pub fn inside(&self, line: usize) -> bool {
        self.entered.is_some_and(|(first, last)| (first..=last).contains(&self.start(line)))
    }

    pub fn view(&self, line: usize) -> Frame {
        let frame = self.blocks.get(line).0;
        if self.inside(line) { frame.plain() } else { frame }
    }

    pub fn scroll_of(&self, offset: usize) -> f64 {
        self.scrolls.iter().find(|(first, end, _)| (*first..=*end).contains(&offset)).map_or(0.0, |(_, _, x)| *x)
    }

    pub fn origin(&self, index: usize) -> masonry::kurbo::Vec2 {
        self.paragraph(index).origin(self.top(index)) + Vec2::new(self.slot(index).map_or(0.0, |slot| slot.0), 0.0)
    }

    pub fn placed(&self, range: std::ops::RangeInclusive<usize>) -> impl Iterator<Item = (usize, f64, f64)> + '_ {
        let mut top = self.top(*range.start());
        range.map(move |i| {
            let (at, height) = (top, self.heights.get(i));
            top += height;
            (i, at, height)
        })
    }

    pub fn at_offset(&self, offset: usize) -> usize {
        self.lines.at(offset.saturating_sub(self.base))
    }

    pub fn at_y(&self, y: f64) -> usize {
        self.heights.at(y - self.above)
    }

    pub(super) fn kept(&self) -> (f64, f64) {
        (self.keep.0 - self.above, self.keep.1 - self.above)
    }

    pub fn take_shift(&mut self) -> f64 {
        std::mem::take(&mut self.shift)
    }

    pub fn anchor_line(&self, y: f64) -> usize {
        self.at_y(y + 8.0)
    }

    pub fn anchor_at(&mut self, y: f64) {
        let i = self.anchor_line(y);
        self.hold(self.start(i), self.top(i));
    }

    /// Следующая вёрстка оставит строку с `offset` на высоте `y`: разница уйдёт в прокрутку.
    pub fn hold(&mut self, offset: usize, y: f64) {
        self.anchor = self.placed.then_some((offset, y));
    }

    pub(super) fn start(&self, line: usize) -> usize {
        self.base + self.lines.start(line)
    }

    pub(super) fn span(&self, line: usize) -> Range<usize> {
        self.start(line)..self.base + self.lines.end(line)
    }

    pub fn hit(&self, point: Point) -> (usize, Affinity) {
        let i = self.at_y(point.y.clamp(0.0, self.height()));
        let p = self.paragraph(i);
        let Some(layout) = p.laid() else { return (p.start, Affinity::Downstream) };
        let (local, affinity) = caret::hit(layout, self.slice(p.range()), point - self.origin(i));
        (p.start + local, affinity)
    }

    pub fn unit(&self, offset: usize, point: Point, count: u8) -> Range<usize> {
        let i = self.at_offset(offset);
        let p = self.paragraph(i);
        let Some(layout) = p.laid().filter(|_| count >= 2) else { return offset..offset };
        let unit = caret::unit(layout, self.slice(p.range()), point - self.origin(i), count);
        p.start + unit.start..p.start + unit.end
    }

    fn laid_at(&self, point: Point) -> Option<(&Decor, &Layout<BrushIndex>, Vec2)> {
        let i = self.at_y(point.y.max(0.0));
        let p = self.paragraph(i);
        if matches!(p.fold, Fold::Head | Fold::Member) {
            return None;
        }
        Some((p.decor(), p.laid()?, self.origin(i)))
    }

    pub fn link_at(&self, point: Point) -> Option<&Link> {
        let (decor, layout, origin) = self.laid_at(point)?;
        let local = point - origin;
        decor.link_at(layout, local.x, local.y)
    }

    pub fn warning_at(&self, point: Point) -> Option<(Rect, &str)> {
        let (decor, layout, origin) = self.laid_at(point)?;
        decor.warning_at(layout, point - origin).map(|(rect, text)| (rect + origin, text))
    }

    pub fn natural(&self) -> f64 {
        (0..self.line_count()).filter_map(|i| Some(self.origin(i).x + f64::from(self.paragraph(i).laid()?.width()))).fold(0.0, f64::max)
    }
}
