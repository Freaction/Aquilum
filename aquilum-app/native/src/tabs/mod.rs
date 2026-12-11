#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Empty,
    Note(PathBuf),
    Graph,
    Book(Box<Book>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub file: PathBuf,
    pub page: Option<PathBuf>,
    pub target: Option<PathBuf>,
    pub quote: Option<String>,
}

impl Book {
    pub fn label(&self) -> String {
        crate::reader::title(&self.file).or_else(|| self.file.file_stem().map(|stem| stem.to_string_lossy().into_owned())).unwrap_or_else(|| crate::i18n::t("reader.book"))
    }

    pub fn rename(&mut self, from: &Path, to: &Path) -> bool {
        [Some(&mut self.file), self.page.as_mut(), self.target.as_mut()].into_iter().flatten().fold(false, |changed, path| follow(path, from, to) | changed)
    }
}

fn follow(path: &mut PathBuf, from: &Path, to: &Path) -> bool {
    let Some(moved) = aquilum_core::files::rebase(path, from, to).filter(|moved| moved != path) else { return false };
    *path = moved;
    true
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub id: Uuid,
    pub content: Content,
    pub document_id: Option<Uuid>,
}

impl Tab {
    pub fn empty() -> Self {
        Tab::new(Content::Empty)
    }

    fn new(content: Content) -> Self {
        Tab { id: Uuid::new_v4(), content, document_id: None }
    }

    pub fn path(&self) -> Option<&Path> {
        match &self.content {
            Content::Note(path) => Some(path),
            _ => None,
        }
    }

    pub fn file(&self) -> Option<&Path> {
        self.path().or_else(|| self.book().map(|book| book.file.as_path()))
    }

    pub fn book(&self) -> Option<&Book> {
        match &self.content {
            Content::Book(book) => Some(book),
            _ => None,
        }
    }

    pub fn is_graph(&self) -> bool {
        self.content == Content::Graph
    }

    pub fn document(&self) -> Option<&Path> {
        self.path().or_else(|| self.book().filter(|book| book.quote.is_none()).map(|book| book.page.as_deref().unwrap_or(&book.file)))
    }

    pub fn label(&self) -> String {
        match &self.content {
            Content::Empty => crate::i18n::t("tabs.newTab"),
            Content::Note(path) => path.file_stem().map_or_else(|| crate::i18n::t("tabs.newTab"), |s| s.to_string_lossy().into_owned()),
            Content::Graph => crate::i18n::t("tabs.graph"),
            Content::Book(book) => book.label(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tabs {
    tabs: Vec<Tab>,
    active: Uuid,
}

impl Default for Tabs {
    fn default() -> Self {
        let tab = Tab::empty();
        Tabs { active: tab.id, tabs: vec![tab] }
    }
}

impl Tabs {
    pub fn restore(tabs: Vec<Tab>, active: Option<Uuid>) -> Self {
        if tabs.is_empty() {
            return Tabs::default();
        }
        let active = active.filter(|id| tabs.iter().any(|t| t.id == *id)).unwrap_or(tabs[0].id);
        Tabs { tabs, active }
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active_id(&self) -> Uuid {
        self.active
    }

    pub fn active_index(&self) -> usize {
        self.tabs.iter().position(|t| t.id == self.active).unwrap_or(0)
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active_index()]
    }

    pub fn tab_mut(&mut self, id: Uuid) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn find_path(&self, path: &Path) -> Option<Uuid> {
        self.tabs.iter().find(|t| t.path() == Some(path)).map(|t| t.id)
    }

    pub fn select(&mut self, id: Uuid) -> bool {
        if self.active == id || !self.tabs.iter().any(|t| t.id == id) {
            return false;
        }
        self.active = id;
        true
    }

    pub fn open(&mut self, path: PathBuf) {
        if let Some(id) = self.find_path(&path) {
            self.active = id;
            return;
        }
        if self.tab_mut(self.active).is_none() {
            let tab = Tab::empty();
            self.active = tab.id;
            self.tabs.push(tab);
        }
        self.replace(self.active, path);
    }

    pub fn replace(&mut self, id: Uuid, path: PathBuf) {
        if let Some(tab) = self.tab_mut(id) {
            *tab = Tab { id, content: Content::Note(path), document_id: None };
        }
    }

    pub fn open_new(&mut self, path: PathBuf) {
        if let Some(id) = self.find_path(&path) {
            self.active = id;
            return;
        }
        self.push(Tab::new(Content::Note(path)));
    }

    pub fn open_graph(&mut self) {
        if let Some(tab) = self.tabs.iter().find(|t| t.is_graph()) {
            self.active = tab.id;
            return;
        }
        self.push(Tab::new(Content::Graph));
    }

    pub fn has_graph(&self) -> bool {
        self.tabs.iter().any(Tab::is_graph)
    }

    pub fn find_book(&self, file: &Path) -> Option<Uuid> {
        self.tabs.iter().find(|tab| tab.book().is_some_and(|open| open.file == file && open.quote.is_none())).map(|tab| tab.id)
    }

    pub fn open_book(&mut self, book: Book, new_tab: bool) {
        let same = |tab: &Tab| tab.book().is_some_and(|open| open.file == book.file && open.quote.is_some() == book.quote.is_some());
        if let Some(tab) = self.tabs.iter_mut().find(|tab| same(tab)) {
            if tab.book().and_then(|open| open.page.as_ref()) != book.page.as_ref() {
                tab.document_id = None;
            }
            tab.content = Content::Book(Box::new(book));
            self.active = tab.id;
            return;
        }
        let tab = Tab::new(Content::Book(Box::new(book)));
        if !new_tab && let Some(active) = self.tab_mut(self.active) {
            *active = Tab { id: active.id, ..tab };
            return;
        }
        let at = (self.active_index() + 1).min(self.tabs.len());
        self.active = tab.id;
        self.tabs.insert(at, tab);
    }

    pub fn new_tab(&mut self) {
        self.push(Tab::empty());
    }

    fn push(&mut self, tab: Tab) {
        self.active = tab.id;
        self.tabs.push(tab);
    }

    pub fn close(&mut self, id: Uuid) {
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else { return };
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::empty());
        }
        if id == self.active {
            self.active = self.tabs[index.saturating_sub(1).min(self.tabs.len() - 1)].id;
        }
    }

    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() {
            return false;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        true
    }

    pub fn rename(&mut self, from: &Path, to: &Path) -> bool {
        let mut changed = false;
        for tab in &mut self.tabs {
            changed |= match &mut tab.content {
                Content::Note(path) => follow(path, from, to),
                Content::Book(book) => book.rename(from, to),
                _ => false,
            };
        }
        changed
    }

    pub fn forget(&mut self, gone: impl Fn(&Path) -> bool) {
        for tab in &mut self.tabs {
            if let Content::Book(book) = &mut tab.content
                && [&book.page, &book.target].into_iter().flatten().any(|note| gone(note))
            {
                book.page = book.page.take().filter(|page| !gone(page));
                book.target = book.target.take().filter(|target| !gone(target));
                tab.document_id = None;
            }
        }
    }
}
