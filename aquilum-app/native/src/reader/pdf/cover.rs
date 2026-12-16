use std::path::Path;

use hayro::hayro_syntax::Pdf;
use masonry::peniko::ImageBrush;

use super::sheets::{Sheets, Tile};
use super::worker::Canvas;

const SIDE: f64 = 224.0;

fn read<T>(path: &Path, take: impl FnOnce(&Pdf) -> Option<T> + std::panic::UnwindSafe) -> Option<T> {
    std::panic::catch_unwind(|| take(&Pdf::new(std::fs::read(path).ok()?).ok()?)).ok().flatten()
}

pub fn pages(path: &Path) -> Option<u32> {
    read(path, |pdf| Some(pdf.pages().len() as u32))
}

pub fn poster(path: &Path) -> Option<ImageBrush> {
    read(path, |pdf| {
        let sheets = Sheets::of(pdf)?;
        let page = sheets.size(0);
        let scale = SIDE / page.min_side();
        let side = |length: f64| (length * scale).min(SIDE * 2.0).ceil() as u16;
        Some(Canvas::new().draw(pdf, Tile { page: 0, scale, x: 0, y: 0, width: side(page.width), height: side(page.height) }))
    })
}
