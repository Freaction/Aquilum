use std::path::{Path, PathBuf};

use aquilum_core::search::paths::{is_note, same_path, strip_root};
use masonry::app::RenderRoot;
use masonry::widgets::IndexedStack;

use super::super::App;
use crate::reader::quotes;
use crate::tabs::Content;
use crate::ui::Page;
use crate::ui::widgets::Slot;

pub(in crate::app) enum Reveal {
    At(usize),
    Quote(String),
}

impl App {
    pub(in crate::app) fn show_active(&mut self, root: &mut RenderRoot) {
        if let Some(path) = self.tabs.active().file() {
            self.navigation.push(path);
        }
        self.set_drawer(root, None);
        self.show_suggest(root, None);
        self.close_editor_menu(root);
        let tab = self.tabs.active();
        let stays = match &tab.content {
            Content::Empty => false,
            Content::Note(path) => self.shows(path),
            Content::Graph => self.graph_shown(),
            Content::Book(_) => self.reads(tab),
        };
        if !self.show_tab(root) {
            self.refresh_tabs(root);
            return;
        }
        if !stays {
            self.forget(super::super::Moment::Tab, root);
        }
        self.show_version(root);
        self.refresh_tabs(root);
        self.request_panel(root);
        self.workspace.core.active_note.set(self.note.as_ref().map(|n| n.path.clone()));
        self.start_quick(root);
    }

    pub(in crate::app) fn page(&self) -> Page {
        match self.tabs.active().content {
            Content::Note(_) => Page::Note,
            _ if self.tree.root().is_none() => Page::NoVault,
            Content::Empty => Page::Empty,
            Content::Graph => Page::Graph,
            Content::Book(_) => Page::Reader,
        }
    }

    fn show_tab(&mut self, root: &mut RenderRoot) -> bool {
        let tab = self.tabs.active().clone();
        let opened = self.opened(tab.path().filter(|path| !self.shows(path)));
        let page = self.page();
        match tab.content {
            Content::Note(path) if self.shows(&path) => self.reveal_pending(root, &path, true),
            Content::Note(path) => {
                let Some(opened) = opened else { return false };
                self.leave_note(root);
                match opened {
                    Ok((note, text)) => {
                        self.open_error = None;
                        self.open_error_ids = None;
                        self.text = text;
                        self.note = Some(note);
                        let _zone = aq_trace::zone("открытие: страница заметки");
                        self.render_note(root);
                        self.reveal_pending(root, &path, false);
                    }
                    Err(error) => {
                        let err_str = format!("{error}");
                        report!("заметка {} не прочитана: {err_str}", path.display());
                        self.open_error = Some((path.clone(), err_str.clone()));
                        self.show_open_error(root, &path, &err_str);
                    }
                }
                self.tree.set_active(root, Some(path));
            }
            Content::Book(_) if self.reads(&tab) => {}
            Content::Book(book) if page == Page::Reader => {
                self.leave_page(root);
                if !self.show_reader(root, tab.id, *book) {
                    self.tabs.close(tab.id);
                    return self.show_tab(root);
                }
            }
            _ => self.leave_page(root),
        }
        if page == Page::Graph {
            self.show_graph(root);
        }
        self.show_page(root, page);
        true
    }

    fn leave_page(&mut self, root: &mut RenderRoot) {
        self.leave_note(root);
        self.drop_note_page(root);
        self.tree.set_active(root, None);
    }

    pub(in crate::app) fn show_open_error(&mut self, root: &mut RenderRoot, path: &Path, error: &str) {
        self.text = crop::Rope::new();
        self.note = None;
        self.note_ids = None;
        self.embeds = None;
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let (page, ids) = crate::ui::note::open_error_page(path, error, self.bar_head(&name, None));
        self.open_error_ids = Some(ids);
        if let Some(chrome) = &self.chrome {
            chrome.note_page.edit(root, |mut slot| Slot::set_child(&mut slot, page));
        }
    }

    fn drop_note_page(&mut self, root: &mut RenderRoot) {
        self.embeds = None;
        if self.note_ids.take().is_none() {
            return;
        }
        self.text = crop::Rope::new();
        if let Some(chrome) = &self.chrome {
            chrome.note_page.edit(root, |mut slot| Slot::clear(&mut slot));
        }
    }

    pub(in crate::app) fn leave_note(&mut self, root: &RenderRoot) {
        self.flush_view();
        self.view = None;
        self.restore = None;
        let note = self.note.take();
        self.keep_dictating(root, note);
    }

    pub(in crate::app) fn show_page(&mut self, root: &mut RenderRoot, page: Page) {
        if let Some(chrome) = &self.chrome {
            chrome.pages.edit(root, |mut pages| {
                if pages.widget.active_child() != page as usize {
                    IndexedStack::set_active_child(&mut pages, page as usize);
                }
            });
        }
        self.refresh_dictation_controls(root);
        self.refresh_stats(root);
    }

    pub(crate) fn open(&mut self, root: &mut RenderRoot, path: PathBuf) -> bool {
        self.open_in(root, path, false)
    }

    fn reveal_pending(&mut self, root: &mut RenderRoot, path: &Path, glide: bool) {
        let Some((_, reveal)) = self.pending_reveal.take().filter(|(target, _)| same_path(target, path)) else { return };
        let spot = match reveal {
            Reveal::At(units) => self.byte_of(units)..self.byte_of(units),
            Reveal::Quote(cfi) => {
                let Some(quote) = quotes::find(&crate::rope::Text(&self.text)).into_iter().find(|q| q.cfi == cfi) else { return };
                quote.text
            }
        };
        let hidden = self.hidden;
        self.jump_to(root, spot.start.saturating_sub(hidden)..spot.end.saturating_sub(hidden), glide);
    }

    pub(in crate::app) fn open_in(&mut self, root: &mut RenderRoot, path: PathBuf, new_tab: bool) -> bool {
        self.open_at(root, path, new_tab, None)
    }

    pub(in crate::app) fn open_at(&mut self, root: &mut RenderRoot, path: PathBuf, new_tab: bool, reveal: Option<Reveal>) -> bool {
        if !super::steps::as_file(&path) && !is_note(&path) {
            crate::system::open(&path.to_string_lossy());
            return false;
        }
        if !self.holds(&path)
            && let Some(base) = self.workspace.core.root_of(&path)
        {
            self.switch_workspace(root, base);
            if !self.holds(&path) {
                return false;
            }
        }
        self.pending_reveal = reveal.map(|reveal| (path.clone(), reveal));
        self.place(path, new_tab);
        self.show_active(root);
        true
    }

    pub(in crate::app) fn holds(&self, path: &Path) -> bool {
        self.tree.root().is_some_and(|home| strip_root(home, path).is_some())
    }
}
