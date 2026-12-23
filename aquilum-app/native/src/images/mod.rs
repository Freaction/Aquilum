use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use aquilum_core::recent::Recent;
use masonry::peniko::{Blob, ImageAlphaType, ImageBrush, WeakBlob};

mod decode;
mod kind;
mod shrink;
mod svg;

pub use kind::{MediaKind, extension, file_kind, kind};

pub const MAX_WIDTH: u32 = 1600;
const MIN_WIDTH: u32 = 320;
const MAX_PIXELS: f64 = 1600.0 * 1600.0;
pub const WHOLE: u32 = u16::MAX as u32;
const WHOLE_PIXELS: f64 = 12.0 * 1024.0 * 1024.0;
const RECENT_BYTES: usize = 8 << 20;

const STEP: u32 = 256;

static SHOWN: AtomicU32 = AtomicU32::new(MAX_WIDTH);
static SCALE: AtomicU32 = AtomicU32::new(1f32.to_bits());

const DEFAULT_BOOK_COVER: &[u8] = include_bytes!("../../assets/covers/default-book-cover.webp");

#[derive(Clone)]
pub struct Picture {
    pub image: ImageBrush,
    pub natural: (u32, u32),
    pub vector: bool,
}

struct Cached {
    modified: Option<SystemTime>,
    hollow: ImageBrush,
    natural: (u32, u32),
    vector: bool,
    data: WeakBlob<u8>,
}

struct Cache {
    entries: HashMap<PathBuf, Cached>,
    recent: Recent<u64, ImageBrush>,
}

impl Cache {
    fn keep(&mut self, image: &ImageBrush) {
        self.recent.put(image.image.data.id(), image.clone(), image.image.data.len());
    }
}

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Cache { entries: HashMap::new(), recent: Recent::new(usize::MAX, RECENT_BYTES) })).lock().unwrap_or_else(|e| e.into_inner())
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

pub const EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];

pub fn show(width: f64, scale: f64) {
    SCALE.store((scale as f32).to_bits(), Ordering::Relaxed);
    SHOWN.store(((width * scale).ceil() as u32).clamp(MIN_WIDTH, MAX_WIDTH), Ordering::Relaxed);
}

fn shown() -> u32 {
    SHOWN.load(Ordering::Relaxed)
}

fn drawn(natural: (u32, u32), width: Option<f64>) -> (u32, u32) {
    let scale = f64::from(f32::from_bits(SCALE.load(Ordering::Relaxed)));
    let limit = if width.is_some() { MAX_WIDTH } else { shown() };
    let wanted = (width.unwrap_or(f64::from(natural.0)) * scale).min(f64::from(MAX_WIDTH)).ceil() as u32;
    decode::fill(natural, wanted.next_multiple_of(STEP).min(limit), MAX_PIXELS)
}

fn finish(decoded: decode::Decoded) -> Option<Picture> {
    let alpha = if decoded.vector { ImageAlphaType::AlphaPremultiplied } else { ImageAlphaType::Alpha };
    let image = crate::render::from_rgba(decoded.pixels, decoded.width, decoded.height, alpha)?;
    Some(Picture { image, natural: decoded.natural, vector: decoded.vector })
}

fn budget(limit: u32) -> f64 {
    if limit == WHOLE { WHOLE_PIXELS } else { MAX_PIXELS }
}

pub fn decode_within(bytes: &[u8], limit: u32) -> Option<Picture> {
    finish(decode::decode(bytes, limit, |natural| decode::fill(natural, limit, budget(limit)))?)
}

pub fn decode(bytes: &[u8]) -> Option<ImageBrush> {
    decode_within(bytes, MAX_WIDTH).map(|p| p.image)
}

pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok().or_else(|| svg::dimensions(bytes))
}

pub fn is_svg(text: &str) -> bool {
    let text = text.trim();
    text.ends_with("</svg>") && (text.starts_with("<svg") || text.starts_with("<?xml") || text.starts_with("<!")) && svg::dimensions(text.as_bytes()).is_some()
}

pub fn largest(path: &Path) -> Option<(u32, u32)> {
    let natural = image::image_dimensions(path).ok();
    natural.or_else(|| Some(decode::fill(svg::dimensions(&std::fs::read(path).ok()?)?, WHOLE, WHOLE_PIXELS)))
}

pub fn fitted(natural: (u32, u32), limit: u32) -> (u32, u32) {
    decode::fit(natural, limit, budget(limit))
}

pub fn decoded_size(bytes: &[u8]) -> Option<(u32, u32)> {
    dimensions(bytes).map(|natural| fitted(natural, MAX_WIDTH))
}

pub fn decode_shown(bytes: &[u8], width: Option<f64>) -> Option<Picture> {
    finish(decode::decode(bytes, shown(), |natural| drawn(natural, width))?)
}

pub fn blurry(image: &ImageBrush, natural: (u32, u32), width: Option<f64>) -> bool {
    image.image.width < drawn(natural, width).0
}

pub fn cached(path: &Path, width: Option<f64>) -> Option<Picture> {
    let modified = modified(path);
    let mut cache = cache();
    let entry = cache.entries.get(path).filter(|e| e.modified == modified)?;
    let sharp = if entry.vector { !blurry(&entry.hollow, entry.natural, width) } else { decode::fit(entry.natural, shown(), MAX_PIXELS).0 <= entry.hollow.image.width };
    let data = entry.data.upgrade().filter(|_| sharp);
    let Some(data) = data else {
        cache.entries.remove(path);
        return None;
    };
    let mut image = entry.hollow.clone();
    image.image.data = data;
    let (natural, vector) = (entry.natural, entry.vector);
    cache.keep(&image);
    Some(Picture { image, natural, vector })
}

pub fn remember(path: &Path, picture: &Picture) {
    let modified = modified(path);
    let mut hollow = picture.image.clone();
    hollow.image.data = Blob::new(Arc::new(Vec::<u8>::new()));
    let mut cache = cache();
    cache.entries.retain(|_, e| e.data.upgrade().is_some());
    cache.entries.insert(path.to_path_buf(), Cached { modified, hollow, natural: picture.natural, vector: picture.vector, data: picture.image.image.data.downgrade() });
    cache.keep(&picture.image);
}

pub fn trim() {
    let mut cache = cache();
    cache.recent.clear();
    cache.entries.retain(|_, e| e.data.upgrade().is_some());
}

pub fn picture(path: &Path, width: Option<f64>) -> Option<Picture> {
    if let Some(picture) = cached(path, width) {
        return Some(picture);
    }
    let picture = decode_shown(&std::fs::read(path).ok()?, width)?;
    remember(path, &picture);
    Some(picture)
}

pub fn poster(path: &Path) -> Option<Picture> {
    if let Some(picture) = cached(path, None) {
        return Some(picture);
    }
    let image = if crate::reader::pdf::is_pdf(path) { crate::reader::pdf::poster(path) } else { crate::video::poster(path) }?;
    let picture = Picture { natural: (image.image.width, image.image.height), vector: false, image };
    remember(path, &picture);
    Some(picture)
}

pub fn load(path: &Path) -> Option<ImageBrush> {
    picture(path, Some(f64::from(shown()))).map(|p| p.image)
}

pub fn default_book_cover() -> ImageBrush {
    static COVER: OnceLock<ImageBrush> = OnceLock::new();
    COVER.get_or_init(|| decode(DEFAULT_BOOK_COVER).expect("обложка книги по умолчанию")).clone()
}
