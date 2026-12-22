use aquilum_core::files::follow;
use aquilum_core::search::paths::strip_markdown_extension;

use super::*;

impl App {
    pub(super) fn refresh_home(&mut self) {
        self.home_generation += 1;
        let generation = self.home_generation;
        let Some(root) = self.workspace.root.clone() else {
            let _ = self.home_tx.send((generation, None));
            return;
        };
        let workspace = root.to_string_lossy().into_owned();
        let page = self
            .workspace
            .core
            .ui_state
            .list_workspaces()
            .ok()
            .and_then(|known| known.into_iter().find(|w| w.path == workspace))
            .map(|w| w.home_page.trim().to_owned())
            .unwrap_or_default();
        if page.is_empty() {
            let _ = self.home_tx.send((generation, None));
            (self.workspace.wake)();
            return;
        }
        let core = Arc::clone(&self.workspace.core);
        jobs::deliver("домашняя страница", self.home_tx.clone(), &self.workspace.wake, move || {
            let result = core.resolve_wiki_links(&workspace, &workspace, std::slice::from_ref(&page));
            if matches!(result, Err(aquilum_core::search::error::SearchError::Unavailable { .. })) {
                return None;
            }
            let path = result
                .map_err(|error| report!("домашняя страница не найдена: {error:?}"))
                .ok()
                .and_then(|r| r.paths.into_iter().next().flatten())
                .map(PathBuf::from);
            Some((generation, path))
        });
    }

    pub(super) fn follow_home(&mut self, from: &Path, to: &Path) {
        if let Some(home) = &mut self.home
            && follow(home, from, to)
            && let Some(page) = self.tree.root().and_then(|root| crate::paths::relative(root, home))
        {
            self.save_home(strip_markdown_extension(&page));
        }
    }

    pub(super) fn save_home(&self, page: &str) {
        let Some(root) = self.tree.root() else { return };
        if let Err(error) = self.workspace.core.ui_state.set_home_page(&root.to_string_lossy(), page) {
            report!("домашняя страница не сохранена: {error:?}");
        }
    }

    pub(super) fn on_home_resolved(&mut self, root: &mut RenderRoot) {
        let Some((_, home)) = self.home_rx.try_iter().filter(|(g, _)| *g == self.home_generation).last() else { return };
        if home == self.home {
            return;
        }
        self.home = home;
        let (widget, id) = ui::home_widget(self.home.is_some());
        if let Some(chrome) = &mut self.chrome {
            chrome.home_slot.edit(root, |mut slot| Slot::set_child(&mut slot, widget));
            chrome.home_button = id;
        }
    }
}
