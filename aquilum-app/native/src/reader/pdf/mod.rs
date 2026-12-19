#[cfg(test)]
pub(crate) mod tests;
mod cover;
mod navigate;
mod sheets;
mod tiles;
mod worker;

pub use cover::{pages, poster};

use std::path::Path;
use std::sync::Arc;

use masonry::kurbo::{Affine, Rect, Size, Vec2};
use masonry::peniko::ImageBrush;
use serde::{Deserialize, Serialize};

use super::session::Target;
use sheets::{Sheets, Tile, View};
use worker::{Frame, Worker};

const MAX_SIDE: f64 = 8192.0;
const MAX_PIXELS: f64 = 4_194_304.0;
const MIN_ZOOM: f64 = 0.05;
const MAX_ZOOM: f64 = 16.0;
const END_SLACK: f64 = 1.0;

pub fn is_pdf(path: &Path) -> bool {
    aquilum_core::search::paths::has_extension(path, &["pdf"])
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Position {
    page: usize,
    zoom: f64,
    x: f64,
    y: f64,
    fit: bool,
}

pub struct Session {
    worker: Worker,
    sheets: Option<Arc<Sheets>>,
    position: Position,
    initial: Option<Target>,
    size: Size,
    dpi: f64,
    ribbon: bool,
    wanted: Vec<Tile>,
    visible: usize,
    frames: Vec<Frame>,
    pub error: Option<String>,
}

impl Session {
    pub fn open(path: &Path, target: Target, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Session {
            worker: Worker::new(path.to_path_buf(), wake),
            sheets: None,
            position: Position { page: 0, zoom: 1.0, x: 0.0, y: 0.0, fit: true },
            initial: Some(target),
            size: Size::ZERO,
            dpi: 1.0,
            ribbon: false,
            wanted: Vec::new(),
            visible: 0,
            frames: Vec::new(),
            error: None,
        }
    }

    pub fn total(&self) -> u32 {
        self.sheets.as_ref().map_or(0, |sheets| sheets.count() as u32)
    }

    pub fn current(&self) -> u32 {
        let Some(sheets) = self.sheets.as_ref().filter(|_| self.ribbon) else { return self.position.page as u32 + 1 };
        let (top, room) = (sheets.top(self.position.page, true) + self.position.y, self.size.height / self.scale());
        let ended = top + room + END_SLACK >= sheets.surface(0, true).height;
        if ended { self.total() } else { sheets.at(top + room / 2.0) as u32 + 1 }
    }

    fn surface(&self) -> Size {
        self.sheets.as_ref().map_or(Size::new(1.0, 1.0), |sheets| sheets.surface(self.position.page, self.ribbon))
    }

    pub fn scale(&self) -> f64 {
        self.scale_for(self.surface())
    }

    fn scale_for(&self, surface: Size) -> f64 {
        if self.position.fit { (self.size.width / surface.width).max(0.001) } else { self.position.zoom }
    }

    pub fn location(&self) -> Option<(String, f64)> {
        self.sheets.as_ref()?;
        let position = serde_json::to_string(&self.position).ok()?;
        Some((format!("pdf:{position}"), f64::from(self.current()) / f64::from(self.total())))
    }

    pub fn poll(&mut self) -> bool {
        let inbox = self.worker.take();
        let mut changed = inbox.opened.is_some() || inbox.error.is_some();
        if let Some(sheets) = inbox.opened {
            let last = sheets.count() - 1;
            self.sheets = Some(sheets);
            match self.initial.take() {
                Some(Target::Cfi(text)) => {
                    if let Some(position) = text.strip_prefix("pdf:").and_then(|s| serde_json::from_str::<Position>(s).ok())
                        && position.zoom.is_finite()
                        && position.x.is_finite()
                        && position.y.is_finite()
                    {
                        self.position = Position { page: position.page.min(last), zoom: position.zoom.clamp(MIN_ZOOM, MAX_ZOOM), ..position };
                    }
                }
                Some(Target::Fraction(f)) if f.is_finite() => {
                    self.position.page = ((f.clamp(0.0, 1.0) * f64::from(self.total())).round() as usize).saturating_sub(1).min(last)
                }
                _ => {}
            }
            self.clamp();
            self.request();
        }
        if !inbox.frames.is_empty() {
            changed |= !self.ready() || inbox.frames.iter().any(|f| self.wanted[..self.visible].contains(&f.tile));
            self.frames.extend(inbox.frames);
            self.settle();
        }
        if let Some(error) = inbox.error {
            self.error = Some(error);
        }
        changed
    }

    pub fn trim(&mut self) {
        self.frames.clear();
        self.wanted.clear();
        self.worker.trim();
    }

    pub fn ensure(&mut self, size: Size, ribbon: bool, dpi: f64) {
        if size.width <= 0.0 || size.height <= 0.0 {
            return;
        }
        self.size = size;
        self.ribbon = ribbon;
        self.dpi = dpi.min(MAX_SIDE / size.width.max(size.height)).min((MAX_PIXELS / (size.width * size.height)).sqrt()).max(0.01);
        self.clamp();
        self.request();
    }

    fn view(&self) -> View {
        self.page_view(self.position.page, self.position.x, self.position.y)
    }

    fn page_view(&self, page: usize, x: f64, y: f64) -> View {
        let sheets = self.sheets.as_deref();
        let surface = sheets.map_or(Size::new(1.0, 1.0), |s| s.surface(page, self.ribbon));
        let scale = self.scale_for(surface);
        let spare = (self.size - surface * scale) / 2.0;
        let top = sheets.map_or(0.0, |s| s.top(page, self.ribbon));
        let origin = Vec2::new(spare.width.max(0.0) - x * scale, spare.height.max(0.0) - (top + y) * scale);
        View { page, ribbon: self.ribbon, scale, origin, size: self.size, dpi: self.dpi }
    }

    fn clamp(&mut self) {
        let Some(sheets) = &self.sheets else { return };
        let room = self.surface() - self.size / self.scale();
        self.position.x = self.position.x.clamp(0.0, room.width.max(0.0));
        let y = (sheets.top(self.position.page, self.ribbon) + self.position.y).clamp(0.0, room.height.max(0.0));
        if self.ribbon {
            self.position.page = sheets.at(y);
        }
        self.position.y = y - sheets.top(self.position.page, self.ribbon);
    }

    pub fn wide(&self) -> bool {
        self.surface().width > self.size.width / self.scale() + 1e-6
    }

    pub fn scroll_offset(&self) -> f64 {
        -self.view().snapped().origin.y
    }

    pub fn pages(&self) -> impl Iterator<Item = (Rect, impl Iterator<Item = (&ImageBrush, Affine)>)> {
        let (view, ready) = (self.view().snapped(), self.ready());
        self.sheets.iter().flat_map(move |sheets| {
            sheets.shown(view).map(move |(page, place)| {
                let images = self.frames.iter().filter(move |f| f.tile.page == page && (!ready || f.tile.scale == view.scale * view.dpi));
                (place.transform_rect_bbox(sheets.size(page).to_rect()), images.map(move |f| (&f.image, f.tile.placement(place))))
            })
        })
    }
}
