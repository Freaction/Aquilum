use super::*;

impl App {
    pub fn new_note(&mut self, root: &mut RenderRoot) -> bool {
        self.create_note_titled(root, None, |_| String::new())
    }

    pub(in crate::app) fn made(&mut self, root: &mut RenderRoot, path: &Path) {
        self.files_undo.record(vec![file_ops::Step::Made(path.to_path_buf())]);
        self.tree.paths_changed(root, &[path.to_path_buf()]);
    }

    pub(super) fn create_note_titled(&mut self, root: &mut RenderRoot, title: Option<&str>, content: impl Fn(&str) -> String) -> bool {
        let Some(workspace) = self.tree.root() else { return false };
        let folder = crate::vault_files::notes_dir(&self.workspace.core, workspace);
        match file_ops::create_note(&self.workspace.core, &folder, title, content) {
            Ok(path) => {
                self.made(root, &path);
                self.open(root, path)
            }
            Err(error) => {
                report!("заметка не создана: {error}");
                false
            }
        }
    }

    pub(super) fn create_note_in(&mut self, root: &mut RenderRoot, folder: &Path) -> bool {
        let folder = match self.tree.root() {
            Some(vault) if vault == folder => crate::vault_files::notes_dir(&self.workspace.core, vault),
            _ => folder.to_path_buf(),
        };
        match file_ops::create_note(&self.workspace.core, &folder, None, |_| String::new()) {
            Ok(path) => {
                self.made(root, &path);
                self.tree.reveal(root, &path);
                let opened = self.open(root, path.clone());
                self.tree.start_rename(root, path);
                opened
            }
            Err(error) => {
                report!("заметка не создана: {error}");
                false
            }
        }
    }

    pub(super) fn new_folder(&mut self, root: &mut RenderRoot, folder: &Path, inside: Vec<PathBuf>) {
        match file_ops::create_folder(folder, file_ops::UNTITLED_NOTE, 0) {
            Ok(path) if inside.is_empty() => {
                self.files_undo.record(vec![file_ops::Step::Made(path.clone())]);
                self.show_new_folder(root, path);
            }
            Ok(path) => {
                self.commit_note();
                file_ops::move_all(&self.workspace.core, &self.files_undo, inside, path.clone(), Some(path.clone()));
                self.show_new_folder(root, path);
            }
            Err(error) => report!("папка не создана: {error}"),
        }
    }

    fn show_new_folder(&mut self, root: &mut RenderRoot, path: PathBuf) {
        self.tree.paths_changed(root, std::slice::from_ref(&path));
        self.tree.reveal(root, &path);
        self.tree.start_rename(root, path);
    }
}
