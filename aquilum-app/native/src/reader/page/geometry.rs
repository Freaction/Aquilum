use masonry::core::BrushIndex;
use masonry::kurbo::{Rect, Size};
use masonry::parley::{FontContext, LayoutContext};

use super::Settings;
use super::text::glyph_width;

const GAP: f64 = 0.07;
const MAX_BLOCK: f64 = 1440.0;
const MIN_COLUMN: f64 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub columns: usize,
    pub column_width: f64,
    pub gap: f64,
    pub left: f64,
    pub top: f64,
    pub height: f64,
    pub size: f64,
}

pub fn advance(fcx: &mut FontContext, lcx: &mut LayoutContext<BrushIndex>, settings: &Settings) -> f64 {
    let font = crate::ui::theme::editor_font(&settings.family);
    let width = f64::from(glyph_width(fcx, lcx, "0", font, settings.size, settings.weight));
    if width > 0.0 { width } else { f64::from(settings.size) * 0.5 }
}

pub fn geometry(view: Size, settings: &Settings, max_inline: f64) -> Geometry {
    if settings.scrolled {
        let width = if settings.wide { f64::INFINITY } else { max_inline }.min(view.width - GAP * view.width).max(1.0);
        return Geometry { columns: 1, column_width: width, gap: 0.0, left: ((view.width - width) / 2.0).round(), top: 0.0, height: view.height, size: width };
    }
    let spread = (view.height <= view.width).then(|| columns(view, settings, max_inline, 2)).filter(|two| two.column_width >= MIN_COLUMN * max_inline);
    spread.unwrap_or_else(|| columns(view, settings, max_inline, 1))
}

fn columns(view: Size, settings: &Settings, max_inline: f64, count: usize) -> Geometry {
    let half = GAP / 2.0 * view.width;
    let limit = if settings.wide { f64::INFINITY } else { max_inline * count as f64 - GAP * view.width };
    let middle = (view.width - 4.0 * half).min(limit).max(1.0);
    let size = middle + 2.0 * half;
    let gap = GAP / (1.0 - GAP) * size;
    let column_width = (size / count as f64 - gap).max(1.0);
    let height = (view.height - 2.0 * settings.margin).clamp(1.0, MAX_BLOCK);
    Geometry { columns: count, column_width, gap, left: (view.width - size) / 2.0, top: ((view.height - height) / 2.0).round(), height, size }
}

impl Geometry {
    pub fn column_rect(&self, index: usize) -> Rect {
        let x = self.left + self.gap / 2.0 + index as f64 * (self.column_width + self.gap);
        Rect::new(x, self.top, x + self.column_width, self.top + self.height)
    }
}
