use masonry::app::RenderRoot;

use super::App;

impl App {
    pub(in crate::app) fn on_search_results(&mut self, root: &mut RenderRoot) {
        let answers: Vec<_> = self.search_rx.try_iter().collect();
        let Some(state) = self.searching() else { return };
        let current = state.worker.current();
        let Some(found) = answers.into_iter().rfind(|found| found.generation == current) else { return };
        let kept = std::mem::take(&mut state.refreshed).then(|| state.results.get(state.selected).map(|result| result.path.clone())).flatten();
        match found.response {
            Ok(response) => {
                state.results = response.results;
                state.terms = response.query_terms;
                state.status = Some(response.status);
                state.failed = false;
            }
            Err(error) => {
                report!("поиск не выполнен: {error}");
                state.failed = true;
            }
        }
        state.selected = kept.and_then(|path| state.results.iter().position(|result| result.path == path)).unwrap_or(0);
        self.render_search(root);
    }

    pub(in crate::app) fn search_index_changed(&mut self) {
        let workspace = self.tree.root().map(|p| p.to_path_buf());
        let Some(state) = self.searching() else { return };
        let query = state.query.trim();
        if let Some(workspace) = workspace.filter(|_| !query.is_empty()) {
            state.worker.ask(workspace, query.to_owned());
            state.refreshed = true;
        }
    }

    pub(super) fn query_changed(&mut self, root: &mut RenderRoot, query: String) {
        let workspace = self.tree.root().map(|p| p.to_path_buf());
        let Some(state) = self.searching() else { return };
        state.query = query;
        state.refreshed = false;
        let trimmed = state.query.trim();
        match workspace {
            Some(workspace) if !trimmed.is_empty() => {
                state.worker.ask(workspace, trimmed.to_owned());
                self.show_placeholder(root);
            }
            _ => {
                state.worker.stop();
                state.results.clear();
                state.terms.clear();
                self.render_search(root);
            }
        }
    }
}
