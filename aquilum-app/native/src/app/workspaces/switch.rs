use std::path::{Path, PathBuf};

use aquilum_core::search::paths::canonical_path;
use masonry::app::RenderRoot;

use super::{App, Open, Outcome, Picked, Popup};
use crate::file_ops;
use crate::i18n::{t, t_with};
use crate::session::Session;
use crate::tabs::Tabs;
use crate::ui::file_tree::FileTree;

impl App {
    pub(in crate::app) fn switch_workspace(&mut self, root: &mut RenderRoot, path: PathBuf) -> Outcome {
        let path = canonical_path(&path);
        let readable = crate::system::readable(&path);
        let opened = readable && path.is_dir() && self.workspace.core.ui_state.resolve_workspace(&path.to_string_lossy(), crate::dates::now_ms()).is_ok();
        if !opened {
            report!("база {} не открыта", path.display());
            let error = t_with(if readable { "workspaces.openFailed" } else { "workspaces.noAccess" }, &[("path", &path.to_string_lossy())]);
            if matches!(self.popup, Some(Popup::Workspaces(_))) || self.tree.root().is_some() {
                self.show_workspaces(root, Some(error));
            } else {
                self.vault_error = Some(error);
                self.replace_root(root);
                self.show_active(root);
            }
            return Outcome::default();
        }
        self.close_workspaces(root);
        if self.is_current(&path) {
            return Outcome::default();
        }
        self.load_vault(root, Some(path));
        Outcome { title: true, ..Outcome::default() }
    }

    pub(in crate::app) fn load_vault(&mut self, root: &mut RenderRoot, path: Option<PathBuf>) {
        self.close_reader(root);
        self.leave_note(root);
        if let Some(session) = &mut self.session {
            session.save(&self.workspace.core, &mut self.tabs);
        }
        self.workspace.root = path.clone();
        self.files_undo = crate::file_ops::Journal::default();
        self.tree.keep_offset();
        let memory = crate::memory::Memory::open(path.as_deref());
        (self.session, self.tabs) = match path.as_deref().and_then(|path| Session::open(&self.workspace.core, path)) {
            Some((session, tabs)) => (Some(session), tabs),
            None => (None, Tabs::default()),
        };
        self.tree = FileTree::new(memory.clone(), self.tabs.active().path().map(Path::to_path_buf), std::sync::Arc::clone(&self.workspace.wake));
        self.navigation = crate::navigation::Navigation::load(memory);
        self.text = crop::Rope::new();
        self.vault_error = None;
        self.renaming_tab = None;
        self.rename_field = None;
        self.forget(super::super::Moment::Vault, root);
        self.start_index();
        self.refresh_home();
        self.clean_up();
        self.replace_root(root);
        self.show_active(root);
    }

    pub(in crate::app) fn create_vault(&self) {
        let name = t("workspaces.newName");
        self.pick_folder(crate::system::vaults_home(), move |parent| Picked::NewVault(file_ops::create_folder(&parent, &name, 1).map_err(|error| error.to_string())));
    }

    pub(in crate::app) fn pick_workspace(&self) {
        self.pick_folder(None, Picked::Workspace);
    }

    pub(super) fn pick_folder(&self, home: Option<PathBuf>, then: impl FnOnce(PathBuf) -> Picked + Send + 'static) {
        let start = self.tree.root().and_then(Path::parent).map(Path::to_path_buf);
        self.pick(move || home.or_else(|| crate::native_dialog::pick_folder(start.as_deref())).map(then));
    }

    pub(in crate::app) fn vault_made(&mut self, root: &mut RenderRoot, made: Result<PathBuf, String>) -> bool {
        let path = match made {
            Ok(path) => canonical_path(&path),
            Err(reason) => {
                report!("база не создана: {reason}");
                if self.popup.is_none() || matches!(self.popup, Some(Popup::Workspaces(_))) {
                    self.show_workspaces(root, Some(t_with("workspaces.createFailed", &[("reason", &reason)])));
                }
                return false;
            }
        };
        if self.tree.root().is_none() {
            return self.switch_workspace(root, path).title;
        }
        let remembered = self.workspace.core.ui_state.resolve_workspace(&path.to_string_lossy(), crate::dates::now_ms());
        if let Some(Popup::Workspaces(mut state)) = self.popup.take_if(|popup| matches!(popup, Popup::Workspaces(state) if matches!(state.open, Open::List))) {
            match remembered {
                Ok(id) => state.open = Open::Rename(id),
                Err(error) => state.error = Some(t_with("workspaces.listFailed", &[("reason", &format!("{error:?}"))])),
            }
            self.refresh_rows(root, &mut state);
            self.popup = Some(Popup::Workspaces(state));
        }
        false
    }
}
