mod actions;
mod build;
mod drag;
mod filter;
mod ghost;
pub mod model;
mod parts;
mod pinned;
mod pins;
mod row;
mod scan;
mod store;
#[cfg(test)]
mod testing;
mod window;

use std::path::{Path, PathBuf};

use masonry::app::RenderRoot;
use masonry::core::WidgetId;
use masonry::widgets::Flex;

use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;
use crate::ui::scroll::ScrollArea;
use crate::ui::tokens::size;

use drag::Drag;
use model::{Counts, Lists, TreeModel};
pub use model::{Decor, Press, Sort};
use parts::Toolbar;
use pinned::Pinned;
use store::ExpandedStore;

pub enum TreeAction {
    ContextMenu { targets: Vec<PathBuf>, clicked: PathBuf, folder: bool, at: masonry::kurbo::Point },
    Open { path: PathBuf, new_tab: bool },
    Rename { from: PathBuf, to: PathBuf },
    Move { sources: Vec<PathBuf>, target: PathBuf },
    CreateNote,
    NewNote { folder: PathBuf },
    NewFolder { folder: PathBuf },
    SortMenu { button: WidgetId },
}

pub struct FileTree {
    model: TreeModel,
    drag: Option<Drag>,
    create_button: Option<WidgetId>,
    row_ids: Vec<WidgetId>,
    scroll: Option<Handle<ScrollArea<Flex>>>,
    pinned: Option<Handle<Pinned>>,
    counting: Option<std::sync::mpsc::Receiver<Counts>>,
    indexing: Option<std::sync::mpsc::Receiver<Lists>>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    rename: Option<Handle<TextEditor>>,
    store: ExpandedStore,
    first: usize,
    offset: f64,
    toolbar: Option<Toolbar>,
}

const SPAN: usize = 160;
const MARGIN: usize = 40;

fn step() -> f64 {
    size::SIDEBAR_ITEM_PADDING * 2.0 + size::SIDEBAR_ICON_SIZE + size::SPACE_2
}

impl FileTree {
    pub fn new(root: Option<PathBuf>, data_dir: &Path, wake: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        let store = ExpandedStore::load(data_dir);
        let expanded = root.as_deref().map(|r| store.get(r)).unwrap_or_default();
        let sort = root.as_deref().map(|r| store.sort(r)).unwrap_or_default();
        let offset = root.as_deref().map_or(0.0, |r| store.offset(r));
        let mut model = TreeModel::new(root, expanded);
        model.set_sort(sort);
        for decor in Decor::ALL {
            let entries = model.root().map(|r| store.decor(r, decor)).unwrap_or_default();
            model.load_decor(decor, entries);
        }
        let mut tree = FileTree {
            model,
            drag: None,
            create_button: None,
            row_ids: Vec::new(),
            scroll: None,
            pinned: None,
            counting: None,
            indexing: None,
            wake,
            rename: None,
            store,
            first: Self::first_near(offset),
            offset,
            toolbar: None,
        };
        tree.count_notes();
        tree
    }

    pub fn sort(&self) -> Sort {
        self.model.sort()
    }

    pub fn set_sort(&mut self, root: &mut RenderRoot, sort: Sort) {
        if !self.model.set_sort(sort) {
            return;
        }
        if let Some(workspace) = self.model.root().map(Path::to_path_buf) {
            self.store.set_sort(&workspace, sort);
        }
        self.refresh(root);
    }

    pub fn root(&self) -> Option<&Path> {
        self.model.root()
    }

    pub fn reveal(&mut self, root: &mut RenderRoot, path: &Path) {
        if self.model.filtering() && self.model.index_of(path).is_none() {
            self.filter(root, "");
        }
        self.model.expand_to(path);
        self.save_expanded();
        let index = self.model.index_of(path);
        self.show_row(root, index);
    }

    pub fn set_active(&mut self, root: &mut RenderRoot, path: Option<PathBuf>) {
        self.model.set_active(path);
        let index = self.model.rows().iter().position(|r| r.active);
        self.show_row(root, index);
    }

    pub fn selection(&self) -> Vec<PathBuf> {
        self.model.selection()
    }

    pub fn clear_selection(&mut self, root: &mut RenderRoot) {
        self.model.clear_selection();
        self.refresh(root);
    }

    pub fn paths_changed(&mut self, root: &mut RenderRoot, paths: &[PathBuf]) {
        self.model.refresh_paths(paths);
        self.reindex();
        self.refresh(root);
    }

    pub fn decor(&self, decor: Decor, path: &Path) -> Option<&'static str> {
        self.model.decor(decor, path)
    }

    pub fn decorate(&mut self, root: &mut RenderRoot, decor: Decor, paths: &[PathBuf], name: Option<&'static str>) {
        self.model.decorate(decor, paths, name);
        self.save_decor();
        self.refresh(root);
    }

    fn save_decor(&mut self) {
        if let Some(root) = self.model.root().map(Path::to_path_buf) {
            for decor in Decor::ALL {
                self.store.set_decor(&root, decor, &self.model.decor_entries(decor));
            }
        }
    }

    fn save_expanded(&mut self) {
        if let Some(root) = self.model.root().map(Path::to_path_buf) {
            self.store.set(&root, &self.model.expanded_paths());
        }
    }

    pub fn settle(&mut self, from: &Path, to: Option<&Path>, decor: bool) {
        self.keep_offset();
        self.store.settle(from, to, decor);
        if self.model.root().is_some_and(|root| aquilum_core::search::paths::identity(root) == aquilum_core::search::paths::identity(from)) {
            self.offset = 0.0;
        }
    }

    pub fn keep_offset(&mut self) {
        if let Some(root) = self.model.root().filter(|_| !self.model.filtering()).map(Path::to_path_buf) {
            self.store.set_offset(&root, self.offset);
        }
    }
}
