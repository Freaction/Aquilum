use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use hayro::hayro_interpret::{InterpreterSettings, util::TransformExt};
use hayro::hayro_syntax::Pdf;
use masonry::kurbo::Affine;
use masonry::peniko::ImageBrush;
use vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};

use super::sheets::{Sheets, Tile};

const CACHED_SCALES: usize = 8;

pub struct Frame {
    pub tile: Tile,
    pub image: ImageBrush,
}

#[derive(Default)]
pub struct Inbox {
    pub opened: Option<Arc<Sheets>>,
    pub frames: Vec<Frame>,
    pub error: Option<String>,
}

#[derive(Default)]
struct State {
    queue: Vec<Tile>,
    inbox: Inbox,
    closed: bool,
    trim: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    ready: Condvar,
}

pub struct Worker(Arc<Shared>);

pub struct Canvas<'a> {
    ctx: RenderContext,
    resources: Resources,
    cache: hayro::RenderCache<'a>,
    cached: Vec<(usize, f64)>,
}

impl<'a> Canvas<'a> {
    pub fn new() -> Self {
        let ctx = RenderContext::new_with(1, 1, crate::render::render_settings(0));
        Canvas { ctx, resources: Resources::new(), cache: hayro::RenderCache::new(), cached: Vec::new() }
    }

    pub fn draw(&mut self, pdf: &'a Pdf, tile: Tile) -> ImageBrush {
        let (width, height) = (tile.width, tile.height);
        self.ctx.reset_and_resize(width, height);
        let key = (tile.page, tile.scale);
        if !self.cached.contains(&key) {
            if self.cached.len() == CACHED_SCALES {
                self.cache = hayro::RenderCache::new();
                self.cached.clear();
            }
            self.cached.push(key);
        }
        let page = &pdf.pages()[tile.page];
        let transform = Affine::translate((-f64::from(tile.x), -f64::from(tile.y))) * Affine::scale(tile.scale) * page.initial_transform(true).to_kurbo();
        hayro::render_into(page, &self.cache, &InterpreterSettings::default(), &hayro::RenderSettings::default(), &mut self.ctx, transform);
        self.ctx.flush();
        let mut pixmap = Pixmap::new(width, height);
        let settings = RasterizerSettings { target_init: TargetInit::Clear(vello_cpu::color::palette::css::WHITE), ..Default::default() };
        self.ctx.render_with(&mut pixmap, &mut self.resources, settings);
        self.ctx.reset();
        crate::render::brush(pixmap)
    }
}

impl Worker {
    pub fn new(path: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        let _ = aquilum_core::threads::spawn("страница PDF", move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(path, &worker, &wake)));
            if let Err(error) = outcome.unwrap_or_else(|_| Err("PDF renderer panicked".into())) {
                let mut state = worker.state.lock().unwrap_or_else(|e| e.into_inner());
                state.inbox.error = Some(error);
                drop(state);
                wake();
            }
        });
        Worker(shared)
    }

    pub fn request(&self, tiles: &[Tile], frames: &[Frame]) {
        let mut state = self.0.state.lock().unwrap_or_else(|e| e.into_inner());
        let State { queue, inbox, .. } = &mut *state;
        inbox.frames.retain(|f| tiles.contains(&f.tile));
        queue.clear();
        queue.extend(tiles.iter().copied().filter(|tile| !frames.iter().chain(&inbox.frames).any(|f| f.tile == *tile)));
        if !queue.is_empty() {
            self.0.ready.notify_one();
        }
    }

    pub fn take(&self) -> Inbox {
        std::mem::take(&mut self.0.state.lock().unwrap_or_else(|e| e.into_inner()).inbox)
    }

    pub fn trim(&self) {
        let mut state = self.0.state.lock().unwrap_or_else(|e| e.into_inner());
        state.trim = true;
        state.queue.clear();
        state.inbox.frames.clear();
        self.0.ready.notify_one();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap_or_else(|e| e.into_inner());
        state.closed = true;
        state.queue.clear();
        state.inbox = Inbox::default();
        self.0.ready.notify_one();
    }
}

fn run(path: PathBuf, shared: &Shared, wake: &Arc<dyn Fn() + Send + Sync>) -> Result<(), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let pdf = Pdf::new(data).map_err(|e| format!("{e:?}"))?;
    let sheets = Arc::new(Sheets::of(&pdf).ok_or("PDF contains no readable pages")?);
    shared.state.lock().unwrap_or_else(|e| e.into_inner()).inbox.opened = Some(sheets);
    wake();
    let mut canvas = Canvas::new();
    loop {
        let tile = {
            let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            while state.queue.is_empty() && !state.closed && !state.trim {
                state = shared.ready.wait(state).unwrap_or_else(|e| e.into_inner());
            }
            if state.closed {
                return Ok(());
            }
            if std::mem::take(&mut state.trim) { None } else { state.queue.first().copied() }
        };
        let Some(tile) = tile else {
            canvas = Canvas::new();
            crate::system::release_memory();
            continue;
        };
        let image = canvas.draw(&pdf, tile);
        let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
        let accepted = !state.trim && state.queue.contains(&tile);
        if accepted {
            state.queue.retain(|t| *t != tile);
            state.inbox.frames.push(Frame { tile, image });
        }
        drop(state);
        if accepted {
            wake();
        }
    }
}
