use std::path::{Path, PathBuf};

use aquilum_core::search::paths::same_path;
use masonry::app::RenderRoot;

use crate::app::{App, Outcome};
use crate::frontmatter::{self, BOOK_FILE};
use crate::tabs::Content;

impl App {
    pub(super) fn book_note(&self, file: &Path) -> Option<PathBuf> {
        let workspace = self.tree.root()?;
        let leads = |value: &str| crate::vault_files::resolve(Some(workspace), value).is_some_and(|found| same_path(&found, file));
        frontmatter::names(BOOK_FILE).find_map(|name| {
            let rows = self.workspace.core.search.note_fields_for_filter(&workspace.to_string_lossy(), &[], &[name]).ok().flatten()?;
            rows.into_iter().find(|(_, fields)| fields.iter().any(|field| frontmatter::is_key(&field.key, BOOK_FILE) && leads(&field.text))).map(|(path, _)| PathBuf::from(path))
        })
    }

    pub(in crate::app) fn reader_has_note(&self) -> bool {
        self.reader.as_ref().is_some_and(|state| state.book.page.is_some() || self.book_note(&state.book.file).is_some())
    }

    pub(in crate::app) fn open_book_note(&mut self, root: &mut RenderRoot) -> Outcome {
        let Some(page) = self.reader_note(root) else { return Outcome::default() };
        Outcome { title: self.open_in(root, page, true), ..Outcome::default() }
    }

    pub(super) fn reader_note(&mut self, root: &mut RenderRoot) -> Option<PathBuf> {
        let state = self.reader.as_ref()?;
        let page = match state.book.page.clone().or_else(|| self.book_note(&state.book.file)) {
            Some(page) => page,
            None => self.create_book_note(root)?,
        };
        let state = self.reader.as_mut()?;
        (state.book.page, state.book.target) = (Some(page.clone()), Some(page.clone()));
        if let Some(tab) = self.tabs.tab_mut(state.tab) {
            tab.content = Content::Book(Box::new(state.book.clone()));
            tab.document_id = None;
        }
        Some(page)
    }

    fn create_book_note(&mut self, root: &mut RenderRoot) -> Option<PathBuf> {
        let state = self.reader.as_ref()?;
        let workspace = self.tree.root()?;
        let (source, link) = (crate::app::templates::book_note_text(self.templates_dir().as_deref()), state.link());
        let text = |title: &str| {
            let mut text = crate::placeholders::apply_placeholders(&source, Some(title));
            if let Some((range, head)) = frontmatter::set(&text, &[(BOOK_FILE, link.clone())]) {
                text.replace_range(range, &head);
            }
            text
        };
        let folder = crate::vault_files::notes_dir(&self.workspace.core, workspace);
        match crate::file_ops::create_note(&self.workspace.core, &folder, Some(&state.book.label()), text) {
            Ok(path) => {
                self.made(root, &path);
                Some(path)
            }
            Err(error) => {
                report!("заметка книги не создана: {error}");
                None
            }
        }
    }
}
