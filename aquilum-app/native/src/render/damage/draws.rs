use std::hash::Hasher;

use masonry::imaging::{FillRef, GeometryRef};
use masonry::kurbo::{Affine, Rect, Vec2};
use masonry::peniko::BrushRef;

use super::hash::H;
use super::{Draw, Solid, Tracker, overlap};

impl Solid {
    pub(super) fn changed(self, old: Solid) -> Vec<Rect> {
        let (new, was) = (self.rect.intersect(self.clip), old.rect.intersect(old.clip));
        let span = new.union(was);
        let r = self.radius;
        let band = |a: f64, b: f64| (a != b).then(|| (a.min(b) - r, a.max(b) + r));
        let columns = [band(was.x0, new.x0), band(was.x1, new.x1)].into_iter().flatten().map(|(x0, x1)| Rect::new(x0, span.y0, x1, span.y1));
        let rows = [band(was.y0, new.y0), band(was.y1, new.y1)].into_iter().flatten().map(|(y0, y1)| Rect::new(span.x0, y0, span.x1, y1));
        let edges: Vec<Rect> = columns.chain(rows).map(|rect| rect.intersect(span)).collect();
        let whole = [new, was];
        let size = |rects: &[Rect]| rects.iter().map(|r| r.width().max(0.0) * r.height().max(0.0)).sum::<f64>();
        if size(&edges) < size(&whole) { edges } else { whole.to_vec() }
    }

    pub(super) fn closest(self, gone: &[Draw]) -> Option<usize> {
        let shared = |old: &Solid| {
            let common = old.rect.intersect(old.clip).intersect(self.rect.intersect(self.clip));
            common.width().max(0.0) * common.height().max(0.0)
        };
        let found = gone.iter().enumerate().filter_map(|(at, d)| Some((at, shared(&d.solid.filter(|o| o.key == self.key)?))));
        found.filter(|&(_, area)| area > 0.0).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(at, _)| at)
    }
}

impl Tracker {
    pub(super) fn add(&mut self, mut h: H, bounds: Rect, steady: Option<(f64, f64)>, solid: Option<(H, f64)>) {
        let level = self.top();
        let rect = bounds.intersect(level.clip);
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        for sprite in &mut self.sprites {
            sprite.covered |= overlap(sprite.bounds(), rect);
        }
        let covers = |vp: Rect| steady.is_some_and(|(y0, y1)| y0 <= vp.y0 && y1 >= vp.y1);
        let steady_inside = match level.region {
            Some(region) => covers(self.regions[region].viewport.intersect(self.frame)),
            None => {
                self.outside(rect, steady);
                false
            }
        };
        h.cut(bounds + Vec2::new(0.0, self.lift(level.region)), level.cut);
        h.0.write_u64(level.state);
        let region = level.region.map(|r| self.regions[r].id);
        let solid = solid.map(|(mut key, radius)| {
            key.0.write_u64(level.state);
            Solid { key: key.finish(), rect: bounds, radius, clip: level.clip }
        });
        let hash = h.finish();
        self.float(hash, rect, level.region.is_none() && !level.faded && self.plain);
        self.draws.push(Draw { hash, rect, region, steady: steady_inside, solid });
    }

    pub(super) fn solid_key(draw: &FillRef<'_>) -> Option<(H, f64)> {
        let [scale_x, skew_y, skew_x, scale_y, _, _] = draw.transform.as_coeffs();
        if !matches!(draw.brush, BrushRef::Solid(_)) || skew_x != 0.0 || skew_y != 0.0 {
            return None;
        }
        let radii = match &draw.shape {
            GeometryRef::Rect(_) => [0.0; 4],
            GeometryRef::RoundedRect(rounded) => {
                let r = rounded.radii();
                [r.top_left, r.top_right, r.bottom_right, r.bottom_left]
            }
            _ => return None,
        };
        let mut key = H::new(5);
        key.f64(scale_x);
        key.f64(scale_y);
        for radius in radii {
            key.f64(radius);
        }
        key.brush(&draw.brush, draw.brush_transform);
        key.composite(draw.composite);
        key.fill_rule(draw.fill_rule);
        Some((key, radii.into_iter().fold(0.0, f64::max) * scale_x.abs().max(scale_y.abs())))
    }

    pub(super) fn outside(&mut self, rect: Rect, steady: Option<(f64, f64)>) {
        let (top, bottom) = (rect.y0.floor(), rect.y1.ceil());
        let (y0, y1) = steady.map_or((bottom, bottom), |(y0, y1)| (y0.max(top), y1.min(bottom)));
        for region in &mut self.regions {
            let pixels = region.viewport.expand();
            if !overlap(pixels, rect) {
                continue;
            }
            if region.ended {
                region.above.push(rect.intersect(pixels));
            } else if !region.started {
                region.exclude(top, y0);
                region.exclude(y1, bottom);
            }
        }
    }

    pub(super) fn steady(&self, shape: &GeometryRef<'_>, transform: Affine, brush: &BrushRef<'_>, band: f64) -> Option<(f64, f64)> {
        if !matches!(brush, BrushRef::Solid(_)) {
            return None;
        }
        let (rect, radius) = match shape {
            GeometryRef::Rect(rect) => (*rect, 0.0),
            GeometryRef::RoundedRect(rounded) => {
                let r = rounded.radii();
                (rounded.rect(), r.top_left.max(r.top_right).max(r.bottom_left).max(r.bottom_right))
            }
            _ => return None,
        };
        self.band(rect, radius + band, transform)
    }

    pub(super) fn band(&self, rect: Rect, inset: f64, transform: Affine) -> Option<(f64, f64)> {
        let [_, skew_y, skew_x, scale_y, _, _] = transform.as_coeffs();
        if skew_x != 0.0 || skew_y != 0.0 || scale_y <= 0.0 {
            return None;
        }
        let steady = transform.transform_rect_bbox(Rect::new(rect.x0, rect.y0 + inset, rect.x1, rect.y1 - inset));
        let clip = self.top().clip;
        Some((steady.y0.max(clip.y0).ceil(), steady.y1.min(clip.y1).floor()))
    }
}
