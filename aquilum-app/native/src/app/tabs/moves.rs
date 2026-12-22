use std::path::{Path, PathBuf};

use aquilum_core::files::follow;
use aquilum_core::search::paths::{same_path, strip_root};
use masonry::app::RenderRoot;

use super::super::App;
use crate::file_ops;

impl App {
    pub(in crate::app) fn follow_moves(&mut self, root: &mut RenderRoot, moves: &[(PathBuf, PathBuf)]) {
        if moves.is_empty() {
            return;
        }
        self.tree.follow(root, moves);
        for (from, to) in moves {
            self.dictation_moved(root, from, to);
            self.follow_home(from, to);
            if self.note.as_mut().is_some_and(|note| follow(&mut note.path, from, to)) {
                self.workspace.core.active_note.set(self.note.as_ref().map(|note| note.path.clone()));
                self.refresh_note_names(root);
            }
            self.relocate_tabs(root, from, to);
        }
    }

    pub(in crate::app) fn rename_file(&mut self, root: &mut RenderRoot, from: PathBuf, to: PathBuf) {
        self.commit_note();
        self.follow_moves(root, &[(from.clone(), to.clone())]);
        let (failed, wake) = (self.failed_renames.0.clone(), std::sync::Arc::clone(&self.workspace.wake));
        file_ops::rename(&self.workspace.core, &self.files_undo, from.clone(), to.clone(), move || {
            let _ = failed.send((from, to));
            wake();
        });
    }

    pub(in crate::app) fn undo_failed_renames(&mut self, root: &mut RenderRoot) {
        while let Ok((from, to)) = self.failed_renames.1.try_recv() {
            self.follow_moves(root, &[(to.clone(), from.clone())]);
            self.tree.paths_changed(root, &[from, to]);
        }
    }

    pub(in crate::app) fn relocate_tabs(&mut self, root: &mut RenderRoot, from: &Path, to: &Path) {
        self.navigation.rename(from, to);
        if !self.tabs.rename(from, to) {
            return;
        }
        self.reader_follows_tab();
        if let Some(session) = &self.session {
            for tab in self.tabs.tabs().iter().filter(|t| t.document().is_some_and(|path| strip_root(to, path).is_some())) {
                session.renamed(&self.workspace.core, tab);
            }
        }
        self.refresh_tabs(root);
    }

    pub(in crate::app) fn close_missing_tabs(&mut self, root: &mut RenderRoot, removed: &[PathBuf]) -> bool {
        let gone = |path: &Path| !path.exists() && path.ancestors().any(|ancestor| removed.iter().any(|gone| same_path(ancestor, gone)));
        let closed: Vec<_> = self.tabs.tabs().iter().filter(|tab| tab.file().is_some_and(gone)).map(|tab| tab.id).collect();
        for id in &closed {
            self.tabs.close(*id);
        }
        self.tabs.forget(gone);
        self.reader_follows_tab();
        if !closed.is_empty() {
            self.show_active(root);
        }
        !closed.is_empty()
    }
}
