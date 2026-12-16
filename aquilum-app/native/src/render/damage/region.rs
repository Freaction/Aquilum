use masonry::kurbo::{Axis, Rect, Vec2};

use super::{Draw, Move, Tracker, overlap};

pub(super) struct Region {
    pub(super) id: u64,
    pub(super) bounds: Rect,
    pub(super) viewport: Rect,
    pub(super) offset: f64,
    pub(super) started: bool,
    pub(super) ended: bool,
    axis: Axis,
    pub(super) band: (f64, f64),
    pub(super) above: Vec<Rect>,
}

impl Region {
    pub(super) fn new(r: super::scroll::Region, bounds: Rect, viewport: Rect, scale: f64) -> Self {
        let offset = (r.offset * scale).round();
        let band = if r.axis == Axis::Horizontal { (viewport.x0, viewport.x1) } else { (viewport.y0, viewport.y1) };
        Self { id: r.id, bounds, viewport, offset, axis: r.axis, started: false, ended: false, band, above: Vec::new() }
    }

    pub(super) fn along(&self, r: Rect) -> Rect {
        if self.axis == Axis::Horizontal { Rect::new(r.y0, r.x0, r.y1, r.x1) } else { r }
    }

    pub(super) fn delta(&self, d: f64) -> Vec2 {
        self.axis.pack_vec2(d, 0.0)
    }

    pub(super) fn occlude(&mut self, cover: Rect, inner: Rect) {
        let (vp, cover, inner) = (self.along(self.viewport), self.along(cover), self.along(inner));
        let middle = (vp.y0 + vp.y1) / 2.0;
        if cover.x0 <= vp.x0 + 0.5 && cover.x1 + 0.5 >= vp.x1 && inner.y0 <= middle && inner.y1 >= middle {
            self.band = (inner.y0.max(vp.y0), inner.y1.min(vp.y1));
            self.above.clear();
        }
    }

    pub(super) fn exclude(&mut self, rect: Rect, steady: Option<Rect>) {
        let vp = self.along(self.viewport);
        let hit = self.along(rect.expand()).intersect(vp);
        let inner = steady.map_or(Rect::ZERO, |r| self.along(r));
        for (start, end) in [(hit.y0, inner.y0.min(hit.y1)), (inner.y1.max(hit.y0), hit.y1)] {
            if end <= start {
                continue;
            }
            if start <= vp.y0 && end <= vp.center().y {
                self.band.0 = self.band.0.max(end);
            } else if end >= vp.y1 && start >= vp.center().y {
                self.band.1 = self.band.1.min(start);
            } else {
                let area = self.along(Rect::new(hit.x0, start, hit.x1, end));
                self.above.push(area);
            }
        }
    }
}

pub(super) struct Past {
    pub(super) id: u64,
    pub(super) viewport: Rect,
    pub(super) offset: f64,
    pub(super) above: Vec<Rect>,
}

impl Tracker {
    pub(super) fn shift(&self, region: &Region) -> Option<f64> {
        let past = self.past.iter().find(|p| p.id == region.id)?;
        let dy = past.offset - region.offset;
        (region.started && dy != 0.0).then_some(dy)
    }

    pub(super) fn moves(&self, shifts: &[Option<f64>], rects: &mut Vec<Rect>) -> Vec<Move> {
        let mut moves = Vec::new();
        for (region, shift) in self.regions.iter().zip(shifts) {
            let Some(dy) = *shift else { continue };
            let content = self.draws.iter().chain(&self.previous).filter(|d| d.region == Some(region.id) && !d.steady).map(|d| d.rect).reduce(|a, b| a.union(b));
            let Some(content) = content else { continue };
            let past = self.past.iter().find(|p| p.id == region.id);
            if let Some(past) = past.filter(|p| p.viewport != region.viewport) {
                rects.extend([past.viewport, region.viewport]);
                continue;
            }
            if dy.abs() >= region.along(region.viewport).height() {
                rects.push(region.viewport);
                continue;
            }
            let vp = region.along(region.viewport);
            let content = region.along(content);
            let frame = region.along(self.frame);
            let inner = Rect::new(vp.x0.ceil(), region.band.0.ceil(), vp.x1.floor(), region.band.1.floor()).intersect(frame);
            let touched = |area: Rect| {
                let hit = |d: &Draw| d.region == Some(region.id) && !d.steady && overlap(d.rect, region.along(area));
                self.draws.iter().any(hit) || self.previous.iter().any(hit)
            };
            let mut moved = Rect::new(vp.x0.floor().max(content.x0.floor()), inner.y0, vp.x1.ceil().min(content.x1.ceil()), inner.y1).intersect(frame);
            for above in region.above.iter().map(|r| region.along(*r)) {
                if above.y0 > inner.y0 + 1.0 || above.y1 < inner.y1 - 1.0 {
                    continue;
                }
                if above.x1 >= moved.x1 - 0.5 && above.x0 > moved.x0 {
                    moved.x1 = above.x0.floor();
                } else if above.x0 <= moved.x0 + 0.5 && above.x1 < moved.x1 {
                    moved.x0 = above.x1.ceil();
                }
            }
            if moved.width() < 1.0 || moved.height() <= dy.abs() {
                rects.push(region.viewport);
                continue;
            }
            let area = region.along(moved);
            let delta = region.delta(dy);
            moves.push(Move { x: area.x0 as u16, y: area.y0 as u16, w: area.width() as u16, h: area.height() as u16, dx: delta.x as i32, dy: delta.y as i32 });
            let start = rects.len();
            rects.push(if dy < 0.0 { Rect::new(moved.x0, moved.y1 + dy, moved.x1, vp.y1) } else { Rect::new(moved.x0, vp.y0, moved.x1, moved.y0 + dy) });
            rects.extend([Rect::new(vp.x0, vp.y0, vp.x1, inner.y0), Rect::new(vp.x0, inner.y1, vp.x1, vp.y1)]);
            for column in [Rect::new(vp.x0, inner.y0, moved.x0, inner.y1), Rect::new(moved.x1, inner.y0, vp.x1, inner.y1)] {
                if column.width() > 0.0 && touched(column) {
                    rects.push(column);
                }
            }
            for r in &mut rects[start..] {
                *r = region.along(*r);
            }
            rects.extend(region.above.iter().map(|r| r.intersect(area)));
            if let Some(past) = past {
                rects.extend(past.above.iter().map(|r| (*r + delta).intersect(area)));
            }
        }
        moves
    }
}
