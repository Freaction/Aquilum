mod book;
mod cache;
mod dataview;
mod links;
mod media;
mod resolver;
#[cfg(test)]
mod testing;

pub use media::{forget_recent, prune_remote};

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aquilum_core::Core;
use aquilum_core::search::paths::is_markdown;
use aquilum_core::threads::Work;

use super::jobs::Queue;
use crate::ui::editor::resolve::{Book, Fetch, Grid, Media, Request, Resolver};
use cache::{Cache, Entry, claim, commit, settle, wanted};

static MEDIA: Queue = Queue::new("вставки: картинки", Work::Background);
static QUERIES: Queue = Queue::new("вставки: запросы", Work::Parallel);

struct Inner {
    core: Arc<Core>,
    root: PathBuf,
    document: PathBuf,
    cache: PathBuf,
    wake: Arc<dyn Fn() + Send + Sync>,
    stamps: AtomicU64,
    changed: AtomicBool,
    grids: Cache<Grid>,
    media: Cache<Media>,
    books: Cache<Book>,
    suggestions: Cache<Vec<String>>,
    links: Mutex<links::Links>,
    book_queue: Mutex<BookQueue>,
    requests: Mutex<Vec<Request>>,
    timers: Mutex<Vec<(String, Instant, u64)>>,
}

#[derive(Default)]
struct BookQueue {
    pending: Vec<(String, u64)>,
    running: bool,
}

impl Inner {
    fn shared(&self, key: &str) -> String {
        format!("{}\0{key}", self.document.parent().unwrap_or(&self.root).display())
    }

    fn touch(&self, changed: bool) {
        if changed {
            self.changed.store(true, Ordering::Release);
        }
        (self.wake)();
    }

    fn workspace(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }

    fn source(&self) -> String {
        self.document.to_string_lossy().into_owned()
    }
}

#[derive(Clone)]
pub struct Embeds(Arc<Inner>);

impl Embeds {
    pub fn new(core: Arc<Core>, root: PathBuf, document: PathBuf, cache: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Embeds(Arc::new(Inner {
            core,
            root,
            document,
            cache,
            wake,
            stamps: AtomicU64::new(0),
            changed: AtomicBool::new(false),
            grids: Cache::default(),
            media: Cache::default(),
            books: Cache::default(),
            suggestions: Cache::default(),
            links: Mutex::default(),
            book_queue: Mutex::default(),
            requests: Mutex::new(Vec::new()),
            timers: Mutex::default(),
        }))
    }

    pub fn root(&self) -> &Path {
        &self.0.root
    }

    pub fn document(&self) -> &Path {
        &self.0.document
    }

    pub fn take_requests(&self) -> Vec<Request> {
        std::mem::take(&mut *self.0.requests.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn forget_queries(&self) {
        forget(&self.0);
    }

    pub fn busy(&self) -> bool {
        fn running<T>(cache: &Cache<T>) -> bool {
            cache.entries.lock().unwrap_or_else(|e| e.into_inner()).values().any(|e| e.running)
        }
        running(&self.0.grids) || running(&self.0.media) || running(&self.0.books)
    }

    pub fn forget_paths(&self, paths: &[PathBuf]) {
        media::forget(paths);
        crate::video::forget(paths);
        let changed = |fetch: &Fetch<Media>| matches!(fetch, Fetch::Ready(m) if m.path.as_ref().is_some_and(|p| paths.contains(p)));
        let mut stale = false;
        for entry in self.0.media.entries.lock().unwrap_or_else(|e| e.into_inner()).values_mut() {
            if changed(&entry.value) || entry.next.as_ref().is_some_and(changed) {
                entry.epoch = u64::MAX;
                stale = true;
            }
        }
        if paths.iter().any(|p| is_markdown(p) || super::book::is_book(p)) {
            self.0.books.epoch.fetch_add(1, Ordering::AcqRel);
            stale = true;
        }
        if stale {
            self.0.touch(true);
        }
    }

    pub fn due(&self) -> Option<Instant> {
        self.0.timers.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(_, at, _)| *at).min()
    }

    pub fn tick(&self, now: Instant) {
        let epoch = self.0.grids.epoch.load(Ordering::Acquire);
        let due: Vec<String> = {
            let mut timers = self.0.timers.lock().unwrap_or_else(|e| e.into_inner());
            let (due, waiting) = std::mem::take(&mut *timers).into_iter().partition(|(_, at, _)| *at <= now);
            *timers = waiting;
            due.into_iter().filter(|(_, _, set)| *set == epoch).map(|(query, _, _)| query).collect()
        };
        for query in due {
            if let Some(entry) = self.0.grids.entries.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&query) {
                entry.epoch = u64::MAX;
            }
            self.dataview(&query);
        }
    }

    pub fn take_changed(&self) -> bool {
        if !self.0.changed.swap(false, Ordering::AcqRel) {
            return false;
        }
        commit(&self.0.grids, &self.0.stamps);
        commit(&self.0.media, &self.0.stamps);
        commit(&self.0.books, &self.0.stamps);
        commit(&self.0.suggestions, &self.0.stamps);
        true
    }

    fn fetch<T: Clone + PartialEq + Send + 'static>(&self, queue: &'static Queue, cache: fn(&Inner) -> &Cache<T>, key: &str, work: impl FnOnce(&Inner) -> Fetch<T> + Send + 'static) -> (Fetch<T>, u64) {
        let (value, stamp, epoch) = claim(cache(&self.0), key);
        let Some(epoch) = epoch else { return (value, stamp) };
        let inner = Arc::clone(&self.0);
        let key = key.to_owned();
        queue.push(move || {
            if wanted(cache(&inner), &key) {
                let result = work(&inner);
                inner.touch(settle(cache(&inner), &key, epoch, result));
            }
        });
        (value, stamp)
    }
}

fn forget(inner: &Arc<Inner>) {
    inner.grids.epoch.fetch_add(1, Ordering::AcqRel);
    inner.suggestions.epoch.fetch_add(1, Ordering::AcqRel);
    inner.books.epoch.fetch_add(1, Ordering::AcqRel);
    links::refresh(inner);
    inner.touch(true);
}

fn refresh_after(inner: &Inner, query: String, seconds: u32) {
    let at = Instant::now() + Duration::from_secs(u64::from(seconds.max(1)));
    let epoch = inner.grids.epoch.load(Ordering::Acquire);
    let mut timers = inner.timers.lock().unwrap_or_else(|e| e.into_inner());
    timers.retain(|(other, _, _)| *other != query);
    timers.push((query, at, epoch));
}

