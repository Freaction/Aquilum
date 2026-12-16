use masonry::kurbo::{Point, Vec2};

use super::{MAX_ZOOM, MIN_ZOOM, Session};

const PAGE_TOP: f64 = 1.0;
const SCREEN_STEP: f64 = 0.9;

impl Session {
    pub fn turn(&mut self, forward: bool) -> bool {
        let Some(sheets) = &self.sheets else { return false };
        let (before, back) = (self.position, !self.ribbon || self.position.y < PAGE_TOP);
        let page = if forward { (before.page + 1).min(sheets.count() - 1) } else { before.page.saturating_sub(usize::from(back)) };
        if page == before.page && (back || forward) {
            return false;
        }
        (self.position.page, self.position.y) = (page, 0.0);
        if !self.ribbon {
            self.position.x = 0.0;
        }
        self.clamp();
        self.request();
        (before.page, before.y) != (self.position.page, self.position.y)
    }

    pub fn step(&mut self, forward: bool) -> bool {
        if !self.ribbon {
            return self.turn(forward);
        }
        let screen = self.size.height * SCREEN_STEP;
        self.pan(Vec2::new(0.0, if forward { -screen } else { screen }))
    }

    pub fn pan(&mut self, delta: Vec2) -> bool {
        if !delta.x.is_finite() || !delta.y.is_finite() {
            return false;
        }
        let before = self.position;
        let scale = self.scale();
        self.position.x -= delta.x / scale;
        self.position.y -= delta.y / scale;
        self.clamp();
        let changed = (before.page, before.x, before.y) != (self.position.page, self.position.x, self.position.y);
        if changed {
            self.request();
        }
        changed
    }

    pub fn zoom(&mut self, factor: f64, at: Point) -> bool {
        if self.sheets.is_none() || !factor.is_finite() || factor <= 0.0 {
            return false;
        }
        let before = self.view();
        let scale = (before.scale * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if scale == before.scale {
            return false;
        }
        let anchor = before.transform().inverse() * at;
        self.position.fit = false;
        self.position.zoom = scale;
        let centered = self.view();
        self.position.x += (centered.transform() * anchor - at).x / scale;
        self.position.y += (centered.transform() * anchor - at).y / scale;
        self.clamp();
        self.request();
        true
    }

    pub fn fit(&mut self, whole: bool) {
        let Some(page) = self.sheets.as_ref().map(|sheets| sheets.size(self.position.page)) else { return };
        self.position.fit = !whole;
        self.position.zoom = (self.size.width / page.width).min(self.size.height / page.height).clamp(MIN_ZOOM, MAX_ZOOM);
        self.position.x = 0.0;
        self.position.y = 0.0;
        self.clamp();
        self.request();
    }
}
