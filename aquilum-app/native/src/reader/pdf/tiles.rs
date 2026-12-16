use masonry::kurbo::Vec2;

use super::Session;
use super::sheets::{Sheets, Tile, View};

const CACHE_PIXELS: u32 = 12 * 1024 * 1024;

impl Session {
    pub fn ready(&self) -> bool {
        !self.wanted.is_empty() && self.wanted[..self.visible].iter().all(|tile| self.frames.iter().any(|f| f.tile == *tile))
    }

    fn sharp(&self, page: usize) -> f64 {
        self.page_view(page, 0.0, 0.0).scale * self.dpi
    }

    fn plan(&self, sheets: &Sheets) -> (Vec<Tile>, usize) {
        let view = self.view().snapped();
        let screen = Vec2::new(0.0, self.size.height);
        let mut views = vec![view, View { origin: view.origin - screen, ..view }, View { origin: view.origin + screen, ..view }];
        if !self.ribbon {
            let near = [view.page + 1, view.page.wrapping_sub(1)].into_iter().filter(|page| *page < sheets.count());
            views.extend(near.map(|page| self.page_view(page, 0.0, 0.0).snapped()));
        }
        let (mut wanted, mut visible, mut pixels): (Vec<Tile>, _, _) = (Vec::new(), 0, 0);
        for (index, view) in views.into_iter().enumerate() {
            let mut add = |tile: Tile| {
                if !wanted.contains(&tile) && (index == 0 || pixels + tile.pixels() <= CACHE_PIXELS) {
                    pixels += tile.pixels();
                    wanted.push(tile);
                }
            };
            for (page, place) in sheets.shown(view) {
                let area = place.inverse().transform_rect_bbox(view.size.to_rect());
                sheets.tiles(page, view.scale * view.dpi, area).for_each(&mut add);
            }
            for (page, _) in sheets.shown(view) {
                sheets.tiles(page, sheets.rough(page), sheets.size(page).to_rect()).for_each(&mut add);
            }
            if index == 0 {
                visible = wanted.iter().filter(|tile| tile.scale == view.scale * view.dpi).count();
            }
        }
        (wanted, visible)
    }

    pub fn request(&mut self) {
        let Some(sheets) = self.sheets.clone().filter(|_| !self.size.is_zero_area() && self.error.is_none()) else { return };
        let (wanted, visible) = self.plan(&sheets);
        if (&wanted, visible) == (&self.wanted, self.visible) {
            return;
        }
        (self.wanted, self.visible) = (wanted, visible);
        self.settle();
        self.worker.request(&self.wanted, &self.frames);
    }

    pub(super) fn settle(&mut self) {
        let Some(sheets) = self.sheets.clone() else { return };
        let (ready, screen) = (self.ready(), self.size.to_rect());
        let shown: Vec<_> = sheets.shown(self.view().snapped()).map(|(page, place)| (page, place, self.sharp(page))).collect();
        let mut spare = CACHE_PIXELS;
        let mut frames = std::mem::take(&mut self.frames);
        frames.reverse();
        frames.retain(|f| {
            let seen = || shown.iter().any(|(page, place, _)| *page == f.tile.page && f.tile.bounds(*place).overlaps(screen));
            self.wanted.contains(&f.tile) || !ready && seen() && {
                let left = spare.checked_sub(f.tile.pixels());
                spare = left.unwrap_or(0);
                left.is_some()
            }
        });
        frames.reverse();
        frames.sort_by_key(|f| {
            let sharp = shown.iter().any(|(page, _, sharp)| *page == f.tile.page && *sharp == f.tile.scale);
            if sharp { 2 } else { u8::from(f.tile.scale != sheets.rough(f.tile.page)) }
        });
        self.frames = frames;
    }
}
