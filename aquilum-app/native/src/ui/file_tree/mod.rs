mod actions;
mod bookmarks;
mod build;
mod drag;
mod filter;
mod ghost;
pub mod model;
mod parts;
mod pinned;
mod pins;
mod row;
mod save;
mod scan;
#[cfg(test)]
mod testing;
mod window;

use std::path::{Path, PathBuf};

use aquilum_core::files::follow;
use masonry::app::RenderRoot;
use masonry::core::WidgetId;
use masonry::widgets::Flex;

use crate::memory::Memory;
use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;
use crate::ui::scroll::ScrollArea;
use crate::ui::tokens::size;
use crate::ui::widgets::Modes;

use drag::Drag;
use model::{Counts, Lists, TreeModel};
pub use model::{Decor, ON, Press, Sort};
use parts::Toolbar;
use pinned::Pinned;

pub enum TreeAction {
    ContextMenu { targets: Vec<PathBuf>, clicked: PathBuf, folder: bool, at: masonry::kurbo::Point },
    Open { path: PathBuf, new_tab: bool },
    Rename { from: PathBuf, to: PathBuf, then: Option<Box<TreeAction>> },
    Move { sources: Vec<PathBuf>, target: PathBuf },
    CreateNote,
    NewNote { folder: PathBuf },
    NewFolder { folder: PathBuf },
    SortMenu { button: WidgetId },
}

impl TreeAction {
    pub fn follow(mut self: Box<Self>, from: &Path, to: &Path) -> Self {
        let paths = match &mut *self {
            TreeAction::ContextMenu { targets, clicked, .. } => targets.iter_mut().chain([clicked]).collect(),
            TreeAction::Open { path, .. } => vec![path],
            _ => Vec::new(),
        };
        for path in paths {
            follow(path, from, to);
        }
        *self
    }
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
    memory: Memory,
    first: usize,
    offset: f64,
    toolbar: Option<Toolbar>,
    modes: Option<Modes<bool>>,
}

const SPAN: usize = 160;
const MARGIN: usize = 40;

fn step() -> f64 {
    size::SIDEBAR_ITEM_PADDING * 2.0 + size::SIDEBAR_ICON_SIZE + size::SPACE_2
}

impl FileTree {
    pub fn new(memory: Memory, active: Option<PathBuf>, wake: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        let state = memory.state().clone();
        let mut model = TreeModel::new(memory.root().map(Path::to_path_buf), state.expanded.iter().map(|path| memory.absolute(path)));
        model.set_sort(state.sort);
        for (decor, names) in state.decor {
            model.load_decor(decor, names.into_iter().map(|(path, name)| (memory.absolute(&path), name)));
        }
        model.show_bookmarks(state.bookmarks);
        model.set_active(active);
        let offset = state.offsets[usize::from(state.bookmarks)];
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
            memory,
            first: Self::first_near(offset),
            offset,
            toolbar: None,
            modes: None,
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
        self.save();
        self.refresh(root);
    }

    pub fn root(&self) -> Option<&Path> {
        self.model.root()
    }

    pub fn reveal(&mut self, root: &mut RenderRoot, path: &Path) {
        self.model.expand_to(path);
        if self.model.filtering() && self.model.index_of(path).is_none() {
            self.filter(root, "");
        }
        if self.model.index_of(path).is_none() {
            self.show_bookmarks(root, false);
        }
        self.save();
        let index = self.model.index_of(path);
        self.show_row(root, index);
    }

    pub fn set_active(&mut self, root: &mut RenderRoot, path: Option<PathBuf>) {
        let index = self.model.set_active(path).then(|| self.model.rows().iter().position(|r| r.active)).flatten();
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
        self.save();
        self.refresh(root);
    }

    pub fn follow(&mut self, root: &mut RenderRoot, moves: &[(PathBuf, PathBuf)]) {
        self.model.follow(moves);
        self.save();
        self.refresh(root);
    }
}
