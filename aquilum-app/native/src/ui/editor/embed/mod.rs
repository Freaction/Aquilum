mod book;
mod dataview;
mod drawing;
mod links;
mod math;
pub mod media;
mod mermaid;
mod metrics;
pub mod panel;
mod shade;
mod spec;
mod tone;

use masonry::imaging::Painter;
use masonry::peniko::Brush;

use super::resolve::Resolver;
use super::table::{Overlay, TableView};
use drawing::Item;
use links::link_hits;
use tone::Tone;

pub use book::{Row as BookRow, books};
pub use dataview::dataview;
pub use drawing::{Action, Drawing};
pub use math::{Formula, formula, math};
pub use media::{MediaHit, MediaOverlay, MediaView};
pub use mermaid::mermaid;
pub use spec::{Font, Spec};

pub fn trim() {
    mermaid::trim();
    math::trim();
}

pub enum View {
    Table(TableView),
    Media(MediaView),
    Drawing(Drawing),
}

impl View {
    pub fn height(&self) -> f64 {
        match self {
            View::Table(t) => t.height,
            View::Media(m) => m.height,
            View::Drawing(d) => d.height,
        }
    }

    pub fn stale(&self, resolver: &dyn Resolver) -> bool {
        match self {
            View::Table(t) => t.cells.iter().any(|cell| cell.doc.stale(resolver)),
            _ => false,
        }
    }

    pub fn paint(&self, painter: &mut Painter<'_>, x: f64, y: f64, palette: &[Brush], overlay: &Overlay, media: &MediaOverlay, hover: Option<usize>) {
        match self {
            View::Table(t) => t.paint(painter, x, y, palette, overlay),
            View::Media(m) => m.paint(painter, x, y, media),
            View::Drawing(d) => d.paint(painter, x, y, overlay.scroll_x, palette, hover, overlay.search.as_ref()),
        }
    }
}
