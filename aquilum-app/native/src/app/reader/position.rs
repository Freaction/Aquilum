use std::time::Instant;

use aquilum_core::history::Source;
use masonry::app::RenderRoot;

use super::ReaderState;
use crate::app::App;
use crate::app::note_page::view::VIEW_SAVE_DELAY;
use crate::frontmatter::{PAGES, READ_PERCENT};
use crate::ui::widgets::Slot;

pub(super) struct Moved {
    cfi: String,
    fraction: f64,
    due: Instant,
}

impl ReaderState {
    pub(super) fn moved(&mut self, cfi: &str, fraction: f64) {
        if self.book.quote.is_none() {
            self.moved = Some(Moved { cfi: cfi.to_owned(), fraction, due: Instant::now() + VIEW_SAVE_DELAY });
        }
    }
}

impl App {
    pub(in crate::app) fn reader_due(&self) -> Option<Instant> {
        self.reader.as_ref()?.moved.as_ref().map(|moved| moved.due)
    }

    pub(in crate::app) fn settle_reader(&mut self, root: &mut RenderRoot, now: Instant) {
        if self.reader_due().is_some_and(|due| due <= now) {
            self.save_reader(root);
        }
    }

    pub fn save_reader(&mut self, root: &mut RenderRoot) {
        if let Some(mut state) = self.reader.take() {
            self.save_position(root, &mut state);
            self.reader = Some(state);
        }
    }

    pub(in crate::app) fn close_reader(&mut self, root: &mut RenderRoot) {
        if self.viewer.take().is_none() && self.reader.is_none() {
            return;
        }
        if let Some(mut state) = self.reader.take() {
            self.save_position(root, &mut state);
        }
        if let Some(chrome) = &self.chrome {
            chrome.reader_page.edit(root, |mut slot| Slot::clear(&mut slot));
        }
    }

    fn save_position(&mut self, root: &mut RenderRoot, state: &mut ReaderState) {
        if let Some((total, position, fraction)) = state.view.get(root).and_then(|v| v.inner().position()) {
            state.total = total;
            state.moved(&position, fraction);
        }
        let Some(Moved { cfi, fraction, .. }) = state.moved.take() else { return };
        let current = ((fraction.clamp(0.0, 1.0) * f64::from(state.total)).round() as u32).min(state.total);
        let (core, vault, key, file, place) = (std::sync::Arc::clone(&self.workspace.core), state.vault.clone(), state.key.clone(), state.book.file.clone(), cfi);
        let embeds = self.embeds.clone();
        crate::disk::run(move || {
            if let Err(error) = core.remember_position(&vault, &key, fraction, Some(place), true) {
                report!("место в книге {} не запомнено: {error}", file.display());
            }
            if let Some(embeds) = embeds {
                embeds.forget_paths(&[file]);
            }
        });
        let Some(page) = state.book.page.clone() else { return };
        let percent = ((f64::from(current) / f64::from(state.total)) * 100.0).round().clamp(0.0, 100.0);
        self.write_fields(root, &page, Source::Reading, &[(PAGES, format!("{current}/{}", state.total)), (READ_PERCENT, format!("{percent}"))]);
    }
}
