use std::collections::HashMap;

use masonry::core::BrushIndex;
use masonry::kurbo::{Point, Rect};
use masonry::parley::{Alignment, Layout};

use super::{ADD, BAR_GAP, GAP, Line, PAD_Y, STRIP, STRIP_PAD, TOP, Cell, TableView, letters};
use crate::ui::editor::document::Document;
use crate::ui::editor::table::{NARROWEST, fit_columns};
use crate::ui::editor::table::model::{Align, DEFAULT_COL, Range2, Table};
use crate::ui::scroll::bar::{Span, THUMB_INSET};
use crate::ui::tokens::size;

pub type Laid = (Document, Option<f64>);

pub trait Typeset {
    fn label(&mut self, text: &str) -> Layout<BrushIndex>;
    fn cell(&mut self, text: &str, align: Alignment) -> Laid;
    fn fit(&mut self, doc: &mut Document, width: Option<f64>);
}

impl Table {
    pub fn alignment(&self, c: usize) -> Alignment {
        match self.aligns[c] {
            Some(Align::Center) => Alignment::Center,
            Some(Align::Right) => Alignment::End,
            _ => Alignment::Start,
        }
    }

    pub fn layout(&self, available: f64, editing: Option<((usize, usize), f64)>, print: bool, set: &mut impl Typeset) -> TableView {
        let (n, m) = (self.rows(), self.cols());
        let numbers: Vec<Layout<BrushIndex>> = (0..n).map(|r| set.label(&(r + 1).to_string())).collect();
        let columns: Vec<Layout<BrushIndex>> = (0..m).map(|c| set.label(&letters(c))).collect();
        let (corner, scroll_w) = match print {
            true => (0.0, available),
            false => (numbers.iter().map(|l| f64::from(l.width()) + STRIP_PAD * 2.0).fold(STRIP, f64::max), (available - ADD).max(STRIP * 2.0)),
        };
        let room = scroll_w - corner - GAP - size::BORDER_1;
        let pad = size::EDITOR_TABLE_CELL_PADDING;
        let mut natural = vec![DEFAULT_COL; m];
        let mut laid = Vec::new();
        for r in 0..n {
            for c in 0..m {
                let region = self.region(r, c);
                if (region.top, region.left) != (r, c) {
                    continue;
                }
                let (mut doc, mut width) = set.cell(&self.cells[r][c], self.alignment(c));
                if !self.explicit && region.right == c {
                    if width.is_none() {
                        set.fit(&mut doc, None);
                        width = Some(doc.natural());
                    }
                    natural[c] = natural[c].max(width.unwrap_or(0.0) + pad * 2.0);
                }
                laid.push((r, c, region, doc, width));
            }
        }
        let widths = if self.explicit { self.widths.clone() } else { fit_columns(&natural, room, if print { 0.0 } else { NARROWEST }) };
        let scale = if print { room / widths.iter().sum::<f64>() } else { 1.0 };
        let mut xs = vec![0.0];
        for w in &widths {
            xs.push(xs.last().copied().unwrap_or(0.0) + w * scale);
        }
        let layout_w = if print { scroll_w } else { xs[m] + corner + GAP + size::BORDER_1 };
        let mut heights = self.heights.clone();
        for (r, c, region, doc, _) in &mut laid {
            set.fit(doc, Some((xs[region.right + 1] - xs[*c] - pad * 2.0).max(1.0)));
            let edited = editing.filter(|(cell, _)| *cell == (*r, *c)).map(|(_, height)| height);
            let need = doc.height().max(edited.unwrap_or(0.0)) + pad * 2.0;
            let have: f64 = heights[*r..=region.bottom].iter().sum();
            if need > have {
                heights[region.bottom] += need - have;
            }
        }
        let mut ys = vec![0.0];
        for h in &heights {
            ys.push(ys.last().copied().unwrap_or(0.0) + h);
        }
        let cells = laid
            .into_iter()
            .map(|(row, col, region, doc, natural)| Cell { row, col, rect: Rect::new(xs[col], ys[row], xs[region.right + 1], ys[region.bottom + 1]), doc, natural })
            .collect();
        let bar = if layout_w > scroll_w { BAR_GAP + size::SCROLLBAR_WIDTH } else { 0.0 };
        TableView { model: self.clone(), height: TOP + ys[n] + ADD + bar + PAD_Y, corner, scroll_w, layout_w, xs, ys, cells, columns, numbers }
    }
}

impl TableView {
    pub fn into_laid(self, laid: &mut HashMap<String, Vec<Laid>>) {
        for cell in self.cells {
            laid.entry(self.model.value(cell.row, cell.col).to_owned()).or_default().push((cell.doc, cell.natural));
        }
    }

    pub fn viewport(&self) -> Rect {
        Rect::new(self.corner, 0.0, self.scroll_w, self.height)
    }

    pub fn edge(&self) -> f64 {
        self.layout_w.min(self.scroll_w)
    }

    pub fn max_scroll(&self) -> f64 {
        (self.layout_w - self.scroll_w).max(0.0)
    }

    pub fn bar_track(&self) -> Option<Rect> {
        let top = TOP + self.ys[self.ys.len() - 1] + ADD + BAR_GAP;
        (self.max_scroll() > 0.0).then(|| Rect::new(0.0, top, self.scroll_w, top + size::SCROLLBAR_WIDTH))
    }

    pub fn bar_span(&self, scroll_x: f64) -> Option<Span> {
        Some(Span { track: self.bar_track()?, viewport: self.scroll_w, content: self.layout_w, offset: scroll_x, reach: THUMB_INSET + BAR_GAP })
    }

    pub(super) fn table_x(&self, scroll_x: f64) -> f64 {
        self.corner + GAP - scroll_x.clamp(0.0, self.max_scroll())
    }

    pub fn resized_line(&self, index: usize, width: f64, scroll_x: f64) -> Line {
        let delta = width - (self.xs[index + 1] - self.xs[index]);
        let max = (self.layout_w + delta - self.scroll_w).max(0.0);
        Line::Col(self.corner + GAP - scroll_x.clamp(0.0, max) + self.xs[index + 1] + delta, true)
    }

    pub fn cell_origin(&self, cell: &Cell, scroll_x: f64) -> Point {
        let pad = size::EDITOR_TABLE_CELL_PADDING;
        Point::new(self.table_x(scroll_x) + cell.rect.x0 + pad, TOP + cell.rect.y0 + pad)
    }

    pub fn cell(&self, r: usize, c: usize) -> Option<&Cell> {
        let (r, c) = self.model.anchor(r, c);
        self.cells.iter().find(|cell| cell.row == r && cell.col == c)
    }

    pub fn range_rect(&self, range: Range2, scroll_x: f64) -> Rect {
        let x = self.table_x(scroll_x);
        Rect::new(x + self.xs[range.left], TOP + self.ys[range.top], x + self.xs[range.right + 1], TOP + self.ys[range.bottom + 1])
    }

    pub fn widths(&self) -> Vec<f64> {
        self.xs.windows(2).map(|w| w[1] - w[0]).collect()
    }

    pub fn heights(&self) -> Vec<f64> {
        self.ys.windows(2).map(|w| w[1] - w[0]).collect()
    }
}
