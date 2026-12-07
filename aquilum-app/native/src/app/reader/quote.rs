use aquilum_core::files::content::FileContent;
use aquilum_core::history::Source;
use aquilum_core::text::content::read_bytes;
use masonry::app::RenderRoot;

use super::{Opening, ReaderState};
use crate::app::App;
use crate::frontmatter::BOOK_FILE;
use crate::reader::quotes;
use crate::ui::reader::ReaderView;

impl App {
    pub(super) fn refresh_reader_quotes(&mut self, root: &mut RenderRoot, state: &ReaderState) {
        let found = match state.book.target.as_deref() {
            Some(path) if self.shows(path) => quotes::find(&crate::rope::Text(&self.text)),
            Some(path) => FileContent::open(path).map(|file| quotes::find(&file)).unwrap_or_default(),
            None => Vec::new(),
        };
        let marks: Vec<(String, String)> = found.into_iter().filter(|q| q.book.as_deref().is_none_or(|b| state.quotes(b))).map(|q| (q.cfi, q.label)).collect();
        state.view.edit(root, |mut v| ReaderView::set_quotes(&mut v, marks));
    }

    pub(super) fn add_quote(&mut self, root: &mut RenderRoot, state: &ReaderState, text: &str, cfi: &str) {
        let Some(target) = state.book.target.clone() else { return };
        let written = self.change_note(root, &target, Source::Me, |current| {
            let line = quotes::format(text, cfi, Some(&state.link()), quotes::find(current).len() + 1);
            let len = current.byte_len();
            let last = read_bytes(current, len.saturating_sub(1)..len).ok()?.first().copied();
            Some((len..len, quotes::appended(last, &line)))
        });
        if !written {
            return;
        }
        state.view.edit(root, |mut v| ReaderView::clear_selection(&mut v));
        self.refresh_reader_quotes(root, state);
    }

    pub(in crate::app) fn open_reader_link(&mut self, root: &mut RenderRoot, url: &str) -> bool {
        let Some((cfi, book)) = crate::links::reader::parse_href(url) else { return false };
        let own = self.fields().and_then(|f| f.text(BOOK_FILE).map(str::to_owned));
        let Some(book_file) = book.clone().or_else(|| own.clone()) else { return true };
        let Some(file) = crate::vault_files::resolve(self.tree.root(), &book_file) else { return true };
        self.open_reader(root, Opening { file, page: None, quote: Some(cfi) });
        true
    }
}
