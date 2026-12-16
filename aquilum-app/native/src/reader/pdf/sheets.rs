use hayro::hayro_syntax::Pdf;
use masonry::kurbo::{Affine, Rect, Size, Vec2};

const GAP: f64 = 12.0;
const TILE: f64 = 2048.0;
const ROUGH: f64 = 512.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub page: usize,
    pub ribbon: bool,
    pub scale: f64,
    pub origin: Vec2,
    pub size: Size,
    pub dpi: f64,
}

impl View {
    pub fn transform(self) -> Affine {
        Affine::translate(self.origin) * Affine::scale(self.scale)
    }

    pub fn snapped(self) -> View {
        View { origin: self.grid(self.origin), ..self }
    }

    fn grid(self, at: Vec2) -> Vec2 {
        Vec2::new((at.x * self.dpi).round(), (at.y * self.dpi).round()) / self.dpi
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub page: usize,
    pub scale: f64,
    pub x: u32,
    pub y: u32,
    pub width: u16,
    pub height: u16,
}

impl Tile {
    pub fn pixels(self) -> u32 {
        u32::from(self.width) * u32::from(self.height)
    }

    pub fn placement(self, page: Affine) -> Affine {
        page * Affine::scale(1.0 / self.scale) * Affine::translate((f64::from(self.x), f64::from(self.y)))
    }

    pub fn bounds(self, page: Affine) -> Rect {
        self.placement(page).transform_rect_bbox(Rect::new(0.0, 0.0, f64::from(self.width), f64::from(self.height)))
    }
}

pub struct Sheets {
    sizes: Vec<Size>,
    tops: Vec<f64>,
    ribbon: Size,
}

impl Sheets {
    pub fn of(pdf: &Pdf) -> Option<Self> {
        let sizes = pdf.pages().iter().map(|page| {
            let (width, height) = page.render_dimensions();
            Size::new(f64::from(width), f64::from(height))
        });
        Self::stack(sizes.collect())
    }

    pub fn stack(sizes: Vec<Size>) -> Option<Self> {
        if sizes.is_empty() || sizes.iter().any(|s| !s.is_finite() || s.is_zero_area()) {
            return None;
        }
        let mut ribbon = Size::new(0.0, -GAP);
        let mut tops = Vec::with_capacity(sizes.len());
        for size in &sizes {
            tops.push(ribbon.height + GAP);
            ribbon = Size::new(ribbon.width.max(size.width), ribbon.height + GAP + size.height);
        }
        Some(Sheets { sizes, tops, ribbon })
    }

    pub fn count(&self) -> usize {
        self.sizes.len()
    }

    pub fn size(&self, page: usize) -> Size {
        self.sizes[page]
    }

    pub fn surface(&self, page: usize, ribbon: bool) -> Size {
        if ribbon { self.ribbon } else { self.sizes[page] }
    }

    pub fn top(&self, page: usize, ribbon: bool) -> f64 {
        if ribbon { self.tops[page] } else { 0.0 }
    }

    pub fn at(&self, y: f64) -> usize {
        self.tops.partition_point(|top| *top <= y).saturating_sub(1)
    }

    pub fn shown(&self, view: View) -> impl Iterator<Item = (usize, Affine)> + '_ {
        let edge = |y: f64| if view.ribbon { self.at((y - view.origin.y) / view.scale) } else { view.page };
        (edge(0.0)..=edge(view.size.height)).filter_map(move |page| {
            let place = Vec2::new((self.surface(page, view.ribbon).width - self.sizes[page].width) / 2.0, self.top(page, view.ribbon));
            let transform = Affine::translate(view.origin + view.grid(place * view.scale)) * Affine::scale(view.scale);
            let rect = transform.transform_rect_bbox(self.sizes[page].to_rect());
            (rect.y1 > 0.0 && rect.y0 < view.size.height).then_some((page, transform))
        })
    }

    pub fn tiles(&self, page: usize, scale: f64, area: Rect) -> impl Iterator<Item = Tile> + use<> {
        let full = (self.sizes[page] * scale).ceil();
        let split = |length: f64, from: f64, to: f64| {
            let parts = (length / TILE).ceil().max(1.0);
            let step = (length / parts).ceil();
            let range = (from * scale / step).floor().max(0.0) as u32..(to * scale / step).ceil().min(parts) as u32;
            range.map(move |i| (i * step as u32, (length - f64::from(i) * step).min(step) as u16))
        };
        let columns = split(full.width, area.x0, area.x1);
        split(full.height, area.y0, area.y1).flat_map(move |(y, height)| columns.clone().map(move |(x, width)| Tile { page, scale, x, y, width, height }))
    }

    pub fn rough(&self, page: usize) -> f64 {
        ROUGH / self.sizes[page].max_side()
    }
}
