mod draws;
mod float;
mod glyphs;
mod hash;
pub(super) mod merge;
mod region;
mod sink;
mod stack;

use masonry::kurbo::{Affine, Rect, RoundedRect};


use super::scroll::{self, close};
use super::sprite::Sprite;
pub use float::Floating;
use region::{Past, Region};

#[derive(Clone, Copy)]
struct Draw {
    hash: u64,
    rect: Rect,
    region: Option<u64>,
    steady: bool,
    solid: Option<Solid>,
}

#[derive(Clone, Copy)]
struct Solid {
    key: u64,
    rect: Rect,
    radius: f64,
    clip: Rect,
}

#[derive(Clone, Copy)]
struct Level {
    state: u64,
    clip: Rect,
    cut: Rect,
    region: Option<usize>,
    faded: bool,
}

const OPEN: Rect = Rect::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub dx: i32,
    pub dy: i32,
}

#[derive(Default)]
pub struct Damage {
    pub areas: Vec<(u16, u16, u16, u16)>,
    pub moves: Vec<Move>,
}

pub struct Tracker {
    frame: Rect,
    stack: Vec<Level>,
    draws: Vec<Draw>,
    previous: Vec<Draw>,
    forced: Vec<Rect>,
    regions: Vec<Region>,
    past: Vec<Past>,
    pub live: Vec<(u64, Rect, Affine, RoundedRect)>,
    pub sprites: Vec<Sprite>,
    sprite_draws: Vec<Draw>,
    pub blit: Option<super::blit::Blit>,
    at: u32,
    plain: bool,
    floats: Vec<float::Float>,
    pub(in crate::render) afloat: Vec<((u16, u16, u16, u16), u64, bool)>,
    pub floating: Vec<Floating>,
    #[cfg(test)]
    pub causes: Vec<Rect>,
}

impl Tracker {
    pub fn new() -> Self {
        Tracker { frame: Rect::ZERO, stack: Vec::new(), draws: Vec::new(), previous: Vec::new(), forced: Vec::new(), regions: Vec::new(), past: Vec::new(), live: Vec::new(), sprites: Vec::new(), sprite_draws: Vec::new(), blit: None, at: 0, plain: true, floats: Vec::new(), afloat: Vec::new(), floating: Vec::new(), #[cfg(test)] causes: Vec::new() }
    }

    pub fn forget(&mut self) {
        self.previous.clear();
        self.past.clear();
        self.afloat.clear();
    }

    pub fn begin(&mut self, width: u16, height: u16, scale: f64) {
        self.frame = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        self.stack.clear();
        self.stack.push(Level { state: 0, clip: self.frame, cut: OPEN, region: None, faded: false });
        self.draws.clear();
        self.live.clear();
        self.sprites.clear();
        self.sprite_draws.clear();
        self.blit = None;
        self.forced.clear();
        self.at = 0;
        self.floats.clear();
        self.floating.clear();
        self.regions = scroll::snapshot()
            .into_iter()
            .map(|r| {
                let bounds = r.viewport.scale_from_origin(scale);
                let viewport = scroll::snap(bounds);
                Region::new(r, bounds, viewport, scale)
            })
            .collect();
    }

    pub fn damage(&mut self) -> Damage {
        let covered: Vec<Draw> = self.sprites.iter().zip(&self.sprite_draws).filter(|(sprite, _)| sprite.covered).map(|(_, draw)| *draw).collect();
        for draw in covered {
            if draw.region.is_none() {
                self.outside(draw.rect, None);
            }
            self.draws.push(draw);
        }
        let shifts: Vec<Option<f64>> = self.regions.iter().map(|r| self.shift(r)).collect();
        self.settle(&shifts);
        let mut rects = Vec::new();
        rects.append(&mut self.forced);
        super::sprite::cover(&self.sprites);
        let keys = |items: &[Draw], other: &[Draw]| {
            let mut keys = Vec::new();
            for (index, draw) in items.iter().enumerate() {
                if other.get(index).is_none_or(|old| draw.hash != old.hash) {
                    keys.push((draw.hash, index));
                }
            }
            keys.sort_unstable();
            keys
        };
        let current = keys(&self.draws, &self.previous);
        let previous = keys(&self.previous, &self.draws);
        let (mut i, mut j) = (0, 0);
        let (mut added, mut gone) = (Vec::new(), Vec::new());
        while i < current.len() || j < previous.len() {
            match (current.get(i), previous.get(j)) {
                (Some(a), Some(b)) if a.0 == b.0 => {
                    i += 1;
                    j += 1;
                }
                (Some(a), b) if b.is_none_or(|b| a.0 < b.0) => {
                    added.push(self.draws[a.1]);
                    i += 1;
                }
                (_, Some(b)) => {
                    gone.push(self.previous[b.1]);
                    j += 1;
                }
                _ => unreachable!(),
            }
        }
        let calm = shifts.iter().all(Option::is_none);
        let (mut solids, rest): (Vec<Draw>, Vec<Draw>) = gone.into_iter().partition(|d| calm && d.solid.is_some());
        for draw in added {
            let pair = draw.solid.filter(|_| calm).and_then(|solid| Some((solid, solid.closest(&solids)?)));
            match pair {
                Some((solid, at)) => rects.extend(solid.changed(solids.swap_remove(at).solid.expect("заливка с ключом"))),
                None => rects.push(draw.rect),
            }
        }
        for draw in solids.into_iter().chain(rest) {
            self.vanished(draw, &shifts, &mut rects);
        }
        #[cfg(test)]
        {
            self.causes = rects.clone();
        }
        let moves = self.moves(&shifts, &mut rects);
        std::mem::swap(&mut self.draws, &mut self.previous);
        self.past = self.regions.drain(..).filter(|r| r.started).map(|r| Past { id: r.id, viewport: r.viewport, offset: r.offset, above: r.above }).collect();
        Damage { areas: self.areas(rects), moves }
    }

    fn vanished(&self, draw: Draw, shifts: &[Option<f64>], rects: &mut Vec<Rect>) {
        let moved = draw.region.and_then(|id| self.regions.iter().zip(shifts).find(|(r, _)| r.id == id));
        if let Some((region, Some(dy))) = moved {
            rects.push((draw.rect + region.delta(*dy)).intersect(region.viewport));
            return;
        }
        rects.push(draw.rect);
        for (region, shift) in self.regions.iter().zip(shifts) {
            if let Some(dy) = shift
                && draw.region != Some(region.id)
            {
                rects.push((draw.rect.intersect(region.viewport) + region.delta(*dy)).intersect(region.viewport));
            }
        }
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    let i = a.intersect(b);
    i.width() > 0.0 && i.height() > 0.0
}
