mod note;
mod position;
mod quote;

use std::path::{Path, PathBuf};

use aquilum_core::history::Source;
use aquilum_core::settings::models::AppConfig;
use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use uuid::Uuid;

use super::book::synthetic_pages;
use super::tabs::open::Reveal;
use super::{App, Outcome};
use crate::frontmatter::{self, PAGES, READER_POSITION};
use crate::reader::page;
use crate::reader::session::{Session, Target};
use crate::tabs::{Book, Tab};
use crate::ui::Page;
use crate::ui::handle::Handle;
use crate::ui::keymap::Command;
use crate::ui::note::page::Bar;
use crate::ui::reader::{ReaderAction, ReaderIds, ReaderView};
use crate::ui::settings::schema::FONT_SIZES;
use crate::ui::widgets::{Pressed, Slot};

pub(super) struct ReaderState {
    tab: Uuid,
    book: Book,
    pub(super) view: Handle<ReaderView>,
    pub(super) ids: ReaderIds,
    pub(super) bar: Bar,
    key: String,
    vault: PathBuf,
    total: u32,
    moved: Option<position::Moved>,
}

impl ReaderState {
    fn link(&self) -> String {
        let file = self.book.file.as_path();
        file.strip_prefix(&self.vault).unwrap_or(file).to_string_lossy().replace('\\', "/")
    }

    fn quotes(&self, book: &str) -> bool {
        crate::vault_files::resolve(Some(&self.vault), book).is_some_and(|found| aquilum_core::search::paths::same_path(&found, &self.book.file))
    }
}

pub(super) struct Opening {
    pub file: PathBuf,
    pub page: Option<PathBuf>,
    pub quote: Option<String>,
}

const FONT_STEP: u32 = 2;

pub fn reader_settings(config: &AppConfig, wide: bool) -> page::Settings {
    let r = &config.reader;
    page::Settings {
        family: r.font.font_family.clone(),
        size: r.font.font_size_base as f32,
        weight: r.font.font_weight as f32,
        line_height: r.line_height,
        justify: r.justify,
        hyphenate: r.hyphenate,
        max_width_ch: r.max_width_ch,
        margin: f64::from(r.margin_px),
        scrolled: r.flow == "scrolled",
        wide,
    }
}

impl App {
    pub(super) fn open_reader(&mut self, root: &mut RenderRoot, opening: Opening) {
        let Opening { file, page, quote } = opening;
        let target = self.note.as_ref().map(|n| n.path.clone());
        self.tabs.open_book(Book { file, page, target, quote }, true);
        self.show_active(root);
    }

    pub(in crate::app) fn read_file(&mut self, file: PathBuf, new_tab: bool) {
        if let Some(id) = self.tabs.find_book(&file) {
            self.tabs.select(id);
            return;
        }
        let page = self.book_note(&file);
        self.tabs.open_book(Book { file, target: page.clone(), page, quote: None }, new_tab);
    }

    pub(in crate::app) fn reader_follows_tab(&mut self) {
        let Some(state) = &mut self.reader else { return };
        if let Some(book) = self.tabs.tabs().iter().find(|tab| tab.id == state.tab).and_then(Tab::book) {
            state.book = book.clone();
        }
    }

    pub(super) fn reads(&self, tab: &Tab) -> bool {
        self.reader.as_ref().is_some_and(|state| state.tab == tab.id && Some(&state.book) == tab.book())
    }

    pub(super) fn show_reader(&mut self, root: &mut RenderRoot, tab: Uuid, book: Book) -> bool {
        self.close_reader(root);
        let Some(workspace) = self.tree.root().map(Path::to_path_buf) else { return false };
        let file = book.file.as_path();
        let fields = book.page.as_ref().and_then(|p| self.note_head(p));
        let fields = fields.as_deref().and_then(frontmatter::parse);
        let key = match aquilum_core::progress::key(file) {
            Ok(key) => key,
            Err(error) => {
                report!("книга {} не открылась: {error}", file.display());
                return false;
            }
        };
        let bytes = std::fs::metadata(file).map_or(0, |m| m.len());
        let existing = fields.as_ref().and_then(|f| f.text(PAGES).map(str::to_owned));
        let pdf = crate::reader::pdf::is_pdf(file);
        let formatted = if pdf { existing.clone().unwrap_or_else(|| "0/1".into()) } else { synthetic_pages(existing.as_deref(), bytes) };
        let (current, total) = frontmatter::parse_pages(&formatted).unwrap_or((0, 1));
        if let Some(page) = &book.page
            && !pdf
            && existing.as_deref() != Some(formatted.as_str())
        {
            self.write_fields(root, page, Source::Reading, &[(PAGES, formatted.clone())]);
        }
        crate::disk::wait();
        let synced = self.workspace.core.last_position(&workspace, &key).and_then(|(_, place)| place);
        let saved = fields.as_ref().and_then(|f| f.text(READER_POSITION)).map(str::to_owned);
        let target_position = match book.quote.clone().or(synced).or(saved) {
            Some(cfi) => Target::Cfi(cfi),
            None if current == 0 => Target::Start,
            None => Target::Fraction(f64::from(current) / f64::from(total)),
        };
        let settings = reader_settings(&self.workspace.core.settings.get_config(), self.interface.wide());
        let (view, ids) = if pdf {
            let session = crate::reader::pdf::Session::open(file, target_position, std::sync::Arc::clone(&self.workspace.wake));
            ReaderView::new_pdf(session, settings, total)
        } else {
            let Some(session) = Session::open(file, target_position) else {
                report!("книга не открылась: {}", file.display());
                return false;
            };
            ReaderView::new(session, settings, total, book.quote.clone())
        };
        let Some(chrome) = &self.chrome else { return false };
        let handle = Handle::of(&view);
        let (page, bar) = crate::ui::reader::page(view, &book.label(), self.interface.focus_mode(), self.compact());
        chrome.reader_page.edit(root, |mut slot| Slot::set_child(&mut slot, page));
        self.show_page(root, Page::Reader);
        root.focus_on(Some(handle.id()));
        let state = ReaderState { tab, book, view: handle, ids, bar, key, vault: workspace, total, moved: None };
        self.refresh_reader_quotes(root, &state);
        self.reader = Some(Box::new(state));
        true
    }

    pub(super) fn release_reader(&mut self, root: &mut RenderRoot) {
        if self.reader.as_ref().is_some_and(|state| state.tab != self.tabs.active_id()) {
            self.close_reader(root);
        }
    }

    pub(super) fn owns_reader_widget(&self, id: WidgetId) -> bool {
        self.reader.as_ref().is_some_and(|state| id == state.view.id() || state.ids.contains(id) || id == state.bar.focus || id == state.bar.more)
    }

    pub(super) fn on_reader_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Outcome {
        let Some(state) = &self.reader else { return Outcome::default() };
        let pressed = action.downcast_ref::<Pressed>().is_some();
        match action.downcast_ref::<ReaderAction>() {
            Some(ReaderAction::QuoteRef(cfi)) => {
                let target = state.book.target.clone();
                let title = target.is_some_and(|target| self.open_at(root, target, true, Some(Reveal::Quote(cfi.clone()))));
                return Outcome { title, ..Outcome::default() };
            }
            Some(ReaderAction::Moved { cfi, fraction }) => {
                let (cfi, fraction) = (cfi.clone(), *fraction);
                if let Some(state) = &mut self.reader {
                    state.moved(&cfi, fraction);
                }
            }
            None if pressed && id == state.bar.focus => self.toggle_focus_mode(root),
            None if pressed && id == state.bar.more => {
                let trigger = root.get_widget(id).map_or(masonry::kurbo::Rect::ZERO, |w| w.ctx().bounding_box());
                self.open_reader_menu(root, trigger);
            }
            None if pressed && Some(id) == state.ids.quote => {
                if let Some((text, cfi)) = state.view.get(root).and_then(|v| v.inner().quote()) {
                    if state.book.target.is_none() && self.reader_note(root).is_none() {
                        return Outcome::default();
                    }
                    let Some(state) = self.reader.take() else { return Outcome::default() };
                    self.add_quote(root, &state, &text, &cfi);
                    self.reader = Some(state);
                }
            }
            None if pressed && state.ids.pdf.contains(&id) => {
                let index = state.ids.pdf.iter().position(|&control| control == id).unwrap_or_default();
                state.view.edit(root, |mut v| ReaderView::pdf_control(&mut v, index));
            }
            None => {}
        }
        Outcome::default()
    }

    fn zoom_book(&mut self, root: &mut RenderRoot, command: Command) {
        let mut config = self.workspace.core.settings.get_config();
        let size = config.reader.font.font_size_base;
        config.reader.font.font_size_base = match command {
            Command::ZoomIn => size + FONT_STEP,
            Command::ZoomOut => size.saturating_sub(FONT_STEP),
            _ => AppConfig::default().reader.font.font_size_base,
        }
        .clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        if config.reader.font.font_size_base == size {
            return;
        }
        if let Err(error) = self.workspace.core.settings.update_config(config) {
            report!("размер шрифта читалки не сохранён: {error}");
        }
        self.apply_reader_settings(root);
    }

    pub(super) fn apply_reader_settings(&self, root: &mut RenderRoot) {
        if let Some(state) = &self.reader {
            let settings = reader_settings(&self.workspace.core.settings.get_config(), self.interface.wide());
            state.view.edit(root, |mut v| ReaderView::set_settings(&mut v, settings));
        }
    }

    pub(super) fn poll_reader(&mut self, root: &mut RenderRoot) {
        let Some(state) = &mut self.reader else { return };
        if let Some(loaded) = state.view.edit(root, |mut v| ReaderView::poll_pdf(&mut v)).flatten().filter(|&n| n > 0) {
            state.total = loaded;
        }
    }

    pub(super) fn drop_reader_frames(&self, root: &mut RenderRoot) {
        if let Some(state) = &self.reader {
            state.view.edit(root, |mut v| ReaderView::trim_pdf(&mut v));
        }
    }

    pub fn reader_zoom(&mut self, root: &mut RenderRoot, command: Command) -> bool {
        let Some(state) = &self.reader else { return false };
        if state.view.get(root).is_some_and(|v| v.inner().is_pdf()) {
            return state.view.edit(root, |mut v| ReaderView::pdf_zoom(&mut v, command)).unwrap_or(false);
        }
        self.zoom_book(root, command);
        true
    }
}
