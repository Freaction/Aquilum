use std::path::{Path, PathBuf};
use std::sync::Arc;

use aquilum_core::bases::Elsewhere;
use aquilum_core::files::gate;
use aquilum_core::history::Source;
use aquilum_core::search::paths::{is_markdown, is_plain_text};
use aquilum_core::search::wiki::target::split;
use masonry::app::RenderRoot;

use crate::app::App;
use crate::app::tabs::open::Reveal;
use crate::links::{self, Target};
use crate::system;

impl App {
    pub(in crate::app) fn open_target(&mut self, root: &mut RenderRoot, target: Target, new_tab: bool) -> bool {
        match target {
            Target::Note(path, offset) => self.open_at(root, path, new_tab, offset.map(Reveal::At)),
            Target::Url(url) if crate::links::reader::is_reader(&url) => {
                self.open_reader_link(root, &url);
                false
            }
            Target::Url(url) => {
                system::open_url(&url);
                false
            }
            Target::Wiki(raw) => self.open_wiki(root, &raw, new_tab),
            Target::Spot(spot) => {
                self.set_drawer(root, None);
                self.jump_to(root, spot, true);
                false
            }
        }
    }

    fn open_wiki(&mut self, root: &mut RenderRoot, raw: &str, new_tab: bool) -> bool {
        let Some(home) = self.tree.root().map(Path::to_path_buf) else { return false };
        let place = match self.workspace.core.elsewhere(raw) {
            None => Some((home.clone(), raw)),
            Some(Elsewhere::Base(base, inner)) => Some((base, inner)),
            Some(Elsewhere::Twins(_) | Elsewhere::Unknown(_)) => None,
        };
        if let Some((base, inner)) = &place {
            let attachment = crate::vault_files::resolve(Some(base.as_path()), split(inner).note).filter(|file| file.is_file() && !is_markdown(file) && !is_plain_text(file));
            if let Some(file) = attachment {
                system::open(&file.to_string_lossy());
                return false;
            }
            if split(inner).note.is_empty() && *base != home {
                return self.switch_workspace(root, base.clone()).title;
            }
        }
        let Some(path) = self.wiki_note(root, &home, raw, place) else { return false };
        let offset = split(raw).anchor.and_then(|anchor| self.anchor_offset(&path, anchor));
        self.open_at(root, path, new_tab, offset.map(Reveal::At))
    }

    fn wiki_note(&mut self, root: &mut RenderRoot, home: &Path, raw: &str, place: Option<(PathBuf, &str)>) -> Option<PathBuf> {
        let current = self.note.as_ref().map(|n| n.path.clone());
        if place.as_ref().is_some_and(|(_, inner)| split(inner).note.is_empty()) {
            return current;
        }
        let core = Arc::clone(&self.workspace.core);
        let source = current.unwrap_or_else(|| home.to_path_buf());
        if let Some(path) = core.resolve_wiki_link(home, &source, raw) {
            return Some(path);
        }
        let Some((base, inner)) = place else {
            self.show_workspaces(root, links::base_warning(&core, raw));
            return None;
        };
        let folder = if split(inner).note.contains(['/', '\\']) { base } else { crate::vault_files::notes_dir(&core, &base) };
        let path = links::linked_file_path(&folder, inner)?;
        self.create_linked_note(root, &path).then_some(path)
    }

    fn create_linked_note(&mut self, root: &mut RenderRoot, path: &Path) -> bool {
        if path.exists() {
            return true;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = gate::create(&self.workspace.core, path, &"", Source::Me, None) {
            report!("{} не создана: {error:?}", path.display());
            return false;
        }
        self.tree.paths_changed(root, std::slice::from_ref(&path.to_path_buf()));
        true
    }
}
