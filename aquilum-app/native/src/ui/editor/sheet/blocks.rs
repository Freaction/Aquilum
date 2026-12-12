use masonry::imaging::Painter;
use masonry::kurbo::{Point, Rect, RoundedRect};
use masonry::peniko::Brush;

use super::{Clips, Sheet};
use crate::ui::editor::embed::panel::{self, Header};
use crate::ui::editor::markdown::{self, Block, Callout, LIST_START, Part, QUOTE_BAR, QUOTE_INSET, line_middle, x_at};
use crate::ui::theme;

const CALLOUT_RADIUS: f64 = 4.0;
const CALLOUT_ALPHA: f32 = 0.12;
const CHECKBOX: f64 = markdown::CHECKBOX as f64;
const RULE: f64 = 2.0;

impl Sheet<'_> {
    fn runs(&self, first: usize, last: usize, same: impl Fn(usize) -> bool, starts: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
        let mut runs = Vec::new();
        let mut i = first;
        while i <= last {
            if same(i) {
                let run = self.doc.around(i, &same, &starts);
                runs.push(run);
                i = run.1;
            }
            i += 1;
        }
        runs
    }

    pub fn blocks(&self, painter: &mut Painter<'_>, first: usize, last: usize, palette: &[Brush]) -> Clips {
        let Some(fonts) = self.doc.markdown.as_ref() else { return Vec::new() };
        let tm = theme::current();
        let block = |j: usize| self.doc.block(j);
        let view = |j: usize| self.doc.view(j);
        let clips = self.codes(painter, first, last, fonts, palette);
        for k in 1..=(first..=last).map(|j| view(j).panels).max().unwrap_or(0) {
            let header = |j: usize| view(j).panels == k && matches!(block(j), Block::Callout { kind: Callout::Typed(_), .. });
            for (top, end) in self.runs(first, last, |j| view(j).panels >= k, header) {
                let index = match block(top) {
                    Block::Callout { kind: Callout::Typed(index), .. } => usize::from(*index),
                    _ => 0,
                };
                let kind = &panel::KINDS[index];
                let close = view(end);
                let lift = f64::from((k - 1 + close.closes).saturating_sub(close.panels)) * panel::PAD;
                let (x, right) = self.edges(top);
                let rect = Rect::new(x + view(top).shell(self.doc.line(top), k, fonts), self.shift.y + self.doc.top(top), right - f64::from(k - 1) * panel::PAD, self.shift.y + self.doc.bottom(end) - lift);
                panel::paint(painter, rect, kind.tone, Some(Header { height: panel::header(fonts.line), icon: Some(kind.icon), button: None }));
            }
        }
        for level in 1..=(first..=last).map(|j| view(j).quote).max().unwrap_or(0) {
            let bare = |j: usize| view(j).quote >= level && level > view(j).panel;
            let book = |j: usize| matches!(block(j), Block::Callout { kind: Callout::Book, .. });
            for (from, to) in self.runs(first, last, bare, book).into_iter().filter(|&(from, _)| !(book(from) && view(from).quote == level)) {
                let dx = view(from).bar(self.doc.line(from), level, fonts);
                let (x, _) = self.edges(from);
                painter.fill(RoundedRect::new(x + dx, self.shift.y + self.doc.top(from) + QUOTE_INSET, x + dx + QUOTE_BAR, self.shift.y + self.doc.bottom(to) - QUOTE_INSET, QUOTE_BAR / 2.0), tm.bg_accent).draw();
            }
        }
        self.guides(painter, first, last, fonts);
        clips
    }

    pub fn backdrop(&self, painter: &mut Painter<'_>, i: usize) {
        let p = self.doc.paragraph(i);
        if let Some(item) = p.block.item()
            && let Some((_, tone)) = item.callout().filter(|_| self.doc.markdown.as_ref().is_some_and(|fonts| fonts.smart.callouts))
        {
            let x = self.shift.x + self.doc.origin(i).x + x_at(p.layout(), item.marker().start) - LIST_START;
            let shape = RoundedRect::new(x, self.shift.y + self.doc.top(i), self.edges(i).1 - p.frame.right(), self.shift.y + self.doc.bottom(i), CALLOUT_RADIUS);
            painter.fill(shape, markdown::tone(&theme::current(), tone).multiply_alpha(CALLOUT_ALPHA)).draw();
        }
        markdown::paint_backgrounds(painter, p.layout(), p.decor(), self.shift + self.doc.origin(i));
    }

    pub fn marks(&self, painter: &mut Painter<'_>, i: usize, palette: &[Brush]) {
        let p = self.doc.paragraph(i);
        let layout = p.layout();
        let origin = self.shift + self.doc.origin(i);
        let selection = p.decor().selection.as_ref();
        if matches!(p.block, Block::Rule) && !Part::Rule.shown(selection, &(p.frame.lead..p.len as usize)) {
            let ((x, right), y, view) = (self.edges(i), self.shift.y + (self.doc.top(i) + self.doc.bottom(i)) / 2.0, self.doc.view(i));
            let left = self.doc.markdown.as_ref().map_or(0.0, |fonts| view.x(self.doc.line(i), fonts));
            painter.fill(Rect::new(x + left, y - RULE / 2.0, right - view.right(), y + RULE / 2.0), theme::current().icon_quiet).draw();
        }
        if let Some(item) = p.block.item() {
            let marker = item.marker();
            if !item.ordered && !Part::Bullet.shown(selection, &item.symbol()) {
                let (x0, x1) = (x_at(layout, marker.start), x_at(layout, marker.start + 1));
                markdown::paint_bullet(painter, Point::new(origin.x + (x0 + x1) / 2.0, origin.y + line_middle(layout)));
            }
            if let Some((range, checked)) = item.task()
                && !Part::Task.shown(selection, &range)
            {
                markdown::paint_check(painter, self.checkbox(i, range.start), checked);
            }
        }
        markdown::paint_boxes(painter, layout, p.decor(), origin, palette);
    }

    pub fn checkbox(&self, i: usize, at: usize) -> Rect {
        let layout = self.doc.paragraph(i).layout();
        let origin = self.shift + self.doc.origin(i);
        let middle = origin.y + line_middle(layout);
        let x = origin.x + x_at(layout, at);
        Rect::new(x, middle - CHECKBOX / 2.0, x + CHECKBOX, middle + CHECKBOX / 2.0)
    }
}
