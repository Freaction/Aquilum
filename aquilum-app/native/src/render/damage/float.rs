use std::ops::Range;

use masonry::kurbo::Rect;

use super::{Tracker, overlap};
use crate::render::layer::{area_of, rect_of};

const MOST: usize = 4;
const LARGEST: u32 = 1 << 19;

pub(super) struct Float {
    host: usize,
    area: Rect,
    above: Range<usize>,
    calls: (u32, u32),
    hash: u64,
    open: bool,
    dead: bool,
}

#[derive(Clone, Copy)]
pub struct Floating {
    pub area: (u16, u16, u16, u16),
    pub room: (u16, u16, u16, u16),
    pub calls: (u32, u32),
    pub hash: u64,
}

impl Tracker {
    fn room(&self, host: usize) -> Option<(u16, u16, u16, u16)> {
        area_of(self.regions[host].viewport, self.frame)
    }

    pub(super) fn float(&mut self, hash: u64, rect: Rect, plain: bool) {
        let host = plain.then(|| self.regions.iter().position(|r| r.ended && overlap(r.viewport.expand(), rect))).flatten();
        let Some((host, room)) = host.and_then(|host| Some((host, self.room(host)?))) else {
            if !plain {
                self.cover(rect);
            }
            return;
        };
        let part = rect.intersect(rect_of(room));
        let (end, at) = (self.regions[host].above.len(), self.at);
        match self.floats.last_mut().filter(|f| f.open && f.host == host && overlap(f.area.inflate(1.0, 1.0), part)) {
            Some(float) => {
                float.area = float.area.union(part);
                float.above.end = end;
                float.calls.1 = at;
                float.hash = float.hash.rotate_left(5) ^ hash;
            }
            None => {
                self.cover(Rect::ZERO);
                self.floats.push(Float { host, area: part, above: end - 1..end, calls: (at, at), hash, open: true, dead: false });
            }
        }
    }

    pub(super) fn cover(&mut self, rect: Rect) {
        for float in &mut self.floats {
            float.open = false;
            float.dead |= overlap(float.area, rect);
        }
    }

    pub(super) fn settle(&mut self, shifts: &[Option<f64>]) {
        let mut seen = Vec::new();
        for float in std::mem::take(&mut self.floats).into_iter().rev() {
            let (Some(area), Some(room)) = (area_of(float.area, self.frame), self.room(float.host)) else { continue };
            let apart = |rect: Rect| !overlap(rect, float.area);
            if float.dead || u32::from(area.2) * u32::from(area.3) > LARGEST || !self.live.iter().all(|live| apart(live.1)) || !self.blit.is_none_or(|blit| apart(blit.rect)) {
                continue;
            }
            let floated = self.floating.len() < MOST && self.afloat.iter().any(|&(kept, hash, was)| (kept, hash) == (area, float.hash) && (was || shifts[float.host].is_some()));
            seen.push((area, float.hash, floated));
            if floated {
                self.regions[float.host].above.drain(float.above);
                self.floating.push(Floating { area, room, calls: float.calls, hash: float.hash });
            }
        }
        self.floating.reverse();
        self.afloat = seen;
    }
}
