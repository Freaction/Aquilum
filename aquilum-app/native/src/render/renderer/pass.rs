use masonry::app::VisualLayerPlan;
use masonry::kurbo::Rect;

use super::{Frame, Renderer};
use crate::output::{Area, Canvas, Target};
use crate::render::damage::Damage;
use crate::render::float::Patch;
use crate::render::layer::{Layer, area, area_of};
use crate::render::paint::{PaintError, Painter};
use crate::render::sieve::Sieve;
use crate::render::sprite;

impl Renderer {
    pub(super) fn lift_sprites(&mut self, canvas: &mut dyn Canvas, touched: &[Area]) {
        let unchanged = self.stamped.as_ref().is_some_and(|(sprites, patches)| {
            sprites.iter().eq(self.sprites.iter().filter(|s| !s.covered)) && patches.iter().copied().eq(self.patches.iter().map(Patch::key))
        });
        if !self.overlay.busy() && unchanged && self.sprite_stamps.untouched(touched) {
            return;
        }
        self.sprite_stamps.restore(canvas);
        self.stamped = None;
    }

    pub(super) fn put_sprites(&mut self, canvas: &mut dyn Canvas) {
        if self.stamped.is_some() {
            return;
        }
        sprite::stamp(&self.sprites, canvas, &mut self.sprite_stamps);
        crate::render::float::stamp(&self.patches, canvas, &mut self.sprite_stamps);
        self.stamped = Some((self.sprites.iter().filter(|s| !s.covered).copied().collect(), self.patches.iter().map(Patch::key).collect()));
    }

    pub(super) fn paint(&mut self, layers: &VisualLayerPlan, full: bool, canvas: &mut dyn Canvas, seconds: f64) -> Result<Vec<Area>, PaintError> {
        let Some((width, height, scale, _)) = self.params else {
            self.lift_sprites(canvas, &[]);
            return Ok(Vec::new());
        };
        let Some(frame) = self.frame(layers) else {
            self.lift_sprites(canvas, &[]);
            return Ok(Vec::new());
        };
        self.painter.regions = crate::render::scroll::snapshot().iter().map(|r| r.viewport.scale_from_origin(scale)).collect();
        let damage = {
            let _zone = aq_trace::zone("поиск изменений");
            self.tracker.begin(width, height, scale);
            frame.paint_into(&mut self.tracker);
            self.tracker.damage()
        };
        let mut damage = if full { Damage { areas: vec![(0, 0, width, height)], moves: Vec::new() } } else { damage };
        let floats = std::mem::take(&mut self.tracker.floating);
        if let Err(err) = self.refloat(&frame, floats, &mut damage, seconds) {
            self.tracker.forget();
            return Err(err);
        }
        let bounds = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let layers = self.tracker.live.iter().filter_map(|&(id, rect, transform, shape)| Some(Layer { id, area: area_of(rect, bounds)?, transform, shape })).collect();
        self.refresh_live(layers, &mut damage, full, seconds);
        let sprites = std::mem::take(&mut self.tracker.sprites);
        self.sprite_changes = sprite::changes(&self.sprites, &sprites);
        self.sprites = sprites;
        self.overlay.damage(&damage);
        #[cfg(test)]
        {
            self.shifts += damage.moves.len();
            self.rastered = damage.areas.clone();
            self.moved = damage.moves.iter().map(|m| (m.x, m.y, m.w, m.h, m.dy)).collect();
            self.causes = std::mem::take(&mut self.tracker.causes);
        }
        let dirty: Vec<Area> = damage.areas.iter().copied().chain(damage.moves.iter().map(|m| (m.x, m.y, m.w, m.h))).map(area).collect();
        let touched: Vec<Area> = dirty.iter().copied().chain(self.due_areas(seconds)).collect();
        self.lift_sprites(canvas, &touched);
        if dirty.is_empty() {
            return Ok(dirty);
        }
        let blit = self.tracker.blit.and_then(|blit| {
            let (pixmap, _) = crate::render::pixels::lookup(blit.id)?;
            Some((blit, blit.inner(&pixmap)?, pixmap))
        });
        #[cfg(test)]
        {
            self.blitted = blit.is_some();
        }
        let (painter, patches) = (&mut self.painter, &self.patches);
        painter.seconds = seconds;
        let mut result = Ok(());
        canvas.with_target(&mut |mut target| {
            for shift in &damage.moves {
                let _zone = aq_trace::zone("сдвиг прокрутки");
                crate::render::scroll::shift_rows(target.pixels, usize::from(target.width), *shift);
            }
            for &rect in &damage.areas {
                let inside = blit.as_ref().and_then(|(_, inner, _)| common(rect, (inner.x as u16, inner.y as u16, inner.w as u16, inner.h as u16)));
                for part in around(rect, inside) {
                    if let Err(err) = raster(painter, &frame, patches, &mut target, part, None) {
                        result = Err(err);
                        return;
                    }
                }
                if let (Some(part), Some((blit, _, pixmap))) = (inside, &blit) {
                    blit.copy(pixmap, target.pixels, usize::from(target.width), part);
                    if let Err(err) = raster(painter, &frame, patches, &mut target, part, Some(blit.id)) {
                        result = Err(err);
                        return;
                    }
                }
            }
        });
        if result.is_err() {
            self.tracker.forget();
        }
        result.map(|()| dirty)
    }
}

fn common(a: Box4, b: Box4) -> Option<Box4> {
    area(a).intersect(area(b)).map(|a| (a.x as u16, a.y as u16, a.w as u16, a.h as u16))
}

fn raster(painter: &mut Painter, frame: &Frame<'_>, patches: &[Patch], target: &mut Target<'_>, part: Box4, after: Option<u64>) -> Result<(), PaintError> {
    let (x, y, w, h) = part;
    let (within, across): (Vec<&Patch>, Vec<&Patch>) = patches.iter().filter(|p| common(part, p.float.area).is_some()).partition(|p| common(part, p.float.room) == Some(part));
    {
        let _zone = aq_trace::zone("кодирование");
        painter.begin(x, y, w, h);
        let (mut at, mut wait) = (0u32, after);
        let keep = |image: Option<u64>| {
            at += 1;
            if wait.is_some() {
                wait = wait.filter(|id| image != Some(*id));
                return false;
            }
            !within.iter().any(|p| (p.float.calls.0..=p.float.calls.1).contains(&at))
        };
        frame.paint_into(&mut Sieve { inner: painter, keep });
        painter.finish()?;
    }
    {
        let _zone = aq_trace::zone("растеризация");
        painter.render_onto(target.pixels, target.width, target.height, (x, y));
        crate::render::night::canvas(target.pixels, usize::from(target.width), part);
    }
    across.into_iter().filter_map(|p| common(part, p.float.area)).try_for_each(|cut| raster(painter, frame, patches, target, cut, after))
}

type Box4 = (u16, u16, u16, u16);

fn around(area: Box4, inside: Option<Box4>) -> impl Iterator<Item = Box4> {
    let (x, y, w, h) = area;
    let parts = match inside {
        None => [area, (0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0)],
        Some((ix, iy, iw, ih)) => [(x, y, w, iy - y), (x, iy + ih, w, y + h - iy - ih), (x, iy, ix - x, ih), (ix + iw, iy, x + w - ix - iw, ih)],
    };
    parts.into_iter().filter(|&(_, _, w, h)| w > 0 && h > 0)
}
