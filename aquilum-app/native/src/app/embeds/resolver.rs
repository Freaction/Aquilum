use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::sync::atomic::Ordering;

use super::{Embeds, Entry, MEDIA, QUERIES, book, claim, dataview, links, media};
use crate::ui::editor::resolve::{Book, Fetch, Grid, Media, Request, Resolver, Unresolved};
use crate::video::Memory;

const SUGGESTIONS: usize = 12;

impl Resolver for Embeds {
    fn dataview(&self, query: &str) -> (Fetch<Grid>, u64) {
        self.fetch(&QUERIES, |i| &i.grids, query, |inner, query| {
            let (result, refresh) = dataview::run(inner, query);
            if let Some(seconds) = refresh {
                dataview::refresh_after(inner, query.to_owned(), seconds);
            }
            result
        })
    }

    fn media(&self, source: &str, wiki: bool, width: Option<f64>) -> (Fetch<Media>, u64) {
        let key = format!("{}{source}", if wiki { "[[" } else { "" });
        {
            let mut entries = self.0.media.entries.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = entries.get_mut(&key) {
                if matches!(&entry.value, Fetch::Ready(Media { image: Some(image), natural, vector: true, .. }) if crate::images::blurry(image, *natural, width)) {
                    entry.epoch = u64::MAX;
                }
            } else if let Some(media) = media::recent(&self.0.shared(&key), width) {
                let epoch = self.0.media.epoch.load(Ordering::Acquire);
                let stamp = self.0.stamps.fetch_add(1, Ordering::AcqRel) + 1;
                entries.insert(key.clone(), Entry { value: Fetch::Ready(media), epoch, running: false, stamp, used: true, next: None });
            }
        }
        self.fetch(&MEDIA, |i| &i.media, &key, move |inner, key| {
            let fetched = media::load(inner, &key[if wiki { 2 } else { 0 }..], wiki, width);
            if let Fetch::Ready(media) = &fetched {
                media::remember(inner.shared(key), media);
            }
            fetched
        })
    }

    fn book(&self, target: &str) -> (Fetch<Book>, u64) {
        let (value, stamp, fresh) = claim(&self.0.books, target);
        if fresh && self.0.asked_books.add(target) {
            let inner = Arc::clone(&self.0);
            QUERIES.push(move || book::drain(&inner));
        }
        (value, stamp)
    }

    fn suggest(&self, query: &str) -> Option<Vec<String>> {
        let (text, key) = (query.to_owned(), query.to_lowercase());
        self.0.suggestions.entries.lock().unwrap_or_else(|e| e.into_inner()).retain(|k, _| *k == key);
        let (fetched, _) = self.fetch(&QUERIES, |i| &i.suggestions, &key, move |inner, _| {
            Fetch::Ready(inner.core.suggest_notes(&inner.workspace(), &text, SUGGESTIONS).unwrap_or_default())
        });
        match fetched {
            Fetch::Ready(titles) => Some(titles),
            _ => None,
        }
    }

    fn unresolved(&self) -> (Arc<Unresolved>, u64) {
        self.0.links.lock().unwrap_or_else(|e| e.into_inner()).unresolved()
    }

    fn resolve(&self, targets: Vec<String>) {
        links::resolve(&self.0, targets);
    }

    fn misspelled(&self, word: &str) -> bool {
        self.0.spelling.misspelled(word)
    }

    fn suggest_min(&self) -> Option<usize> {
        let editor = self.0.core.settings.get_config().editor;
        editor.link_suggest.then_some(editor.link_suggest_min_chars.max(1) as usize)
    }

    fn sweep(&self) {
        self.0.media.sweep(|key| media::forget_key(&self.0.shared(key)));
        self.0.grids.sweep(|_| {});
        self.0.books.sweep(|_| {});
    }

    fn request(&self, request: Request) {
        self.0.requests.lock().unwrap_or_else(|e| e.into_inner()).push(request);
        (self.0.wake)();
    }

    fn video_memory(&self, video: &Path) -> Option<Memory> {
        let place = Arc::new((Arc::clone(&self.0.core), self.0.root.clone(), video.to_path_buf()));
        let (tx, start) = channel();
        let asked = Arc::clone(&place);
        crate::disk::run(move || {
            let (core, root, video) = &*asked;
            let _ = tx.send(aquilum_core::progress::key(video).ok().and_then(|key| core.last_position(root, &key)).map_or(0.0, |(at, _)| at));
        });
        let keep = move |at: f64, settled: bool| {
            let place = Arc::clone(&place);
            crate::disk::run(move || {
                let (core, root, video) = &*place;
                if let Err(error) = aquilum_core::progress::key(video).and_then(|key| core.remember_position(root, &key, at, None, settled)) {
                    report!("место в видео {} не запомнено: {error}", video.display());
                }
            });
        };
        Some(Memory { start, keep: Box::new(keep) })
    }
}
