use super::*;
use crate::ui::editor::embed::View;

impl TextEditor {
    pub(super) fn index_at(&self, point: Point) -> Option<usize> {
        (self.doc.markdown.is_some() && self.laid_out()).then(|| self.doc.at_y(point.y.max(0.0)))
    }

    pub(super) fn embed_x(&self, i: usize) -> f64 {
        self.sheet().embed_x(i)
    }

    pub(super) fn embed_origin(&self, i: usize) -> Vec2 {
        Vec2::new(self.embed_x(i), self.doc.top(i))
    }

    pub(super) fn embed_local(&self, i: usize, point: Point) -> Point {
        point - self.embed_origin(i)
    }

    pub(super) fn embed_local_at(&self, start: usize, point: Point) -> Point {
        self.embed_local(self.doc.at_offset(start), point)
    }

    pub(super) fn head_embed_at(&self, point: Point) -> Option<(Paragraph<'_>, &View, Point)> {
        let i = self.index_at(point)?;
        let p = self.doc.paragraph(i);
        let embed = p.embed.filter(|_| matches!(p.fold, Fold::Head))?;
        Some((p, &embed.view, self.embed_local(i, point)))
    }

    pub(super) fn hit(&self, point: Point) -> (usize, Affinity) {
        let point = point - self.shift();
        let page = !self.single_line && self.relay.is_none();
        if point.y < 0.0 && page {
            return (0, Affinity::Downstream);
        }
        if point.y >= self.doc.height() && page {
            return (self.doc.len(), Affinity::Downstream);
        }
        let y = point.y.clamp(0.0, self.doc.height());
        if let Some((line, _)) = self.drawn_row(y) {
            return (self.doc.paragraph(line).start, Affinity::Downstream);
        }
        if let Some((start, view, local)) = self.doc.media_at(point) {
            let range = self.media_source(start);
            return (if local.x > view.frame.center().x { range.end } else { range.start }, Affinity::Downstream);
        }
        if let Some(head) = self.doc.fold_head(self.doc.at_y(y)) {
            let below = point.y > (self.doc.top(head) + self.doc.bottom(head)) / 2.0;
            return (if below { (self.doc.folded_end(head) + 1).min(self.doc.len()) } else { self.doc.paragraph(head).start }, Affinity::Downstream);
        }
        self.doc.hit(point)
    }
}
