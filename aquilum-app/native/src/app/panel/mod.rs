mod drawer;
mod open;
mod outline;
mod screen;

use std::sync::Arc;

use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};

use aquilum_core::files::document::head;

use super::{App, Outcome, jobs};
use crate::links::{self, Listing, Method, Mode, Request};
use crate::ui::backlinks;
use crate::ui::widgets::{ItemAction, Pressed, Slot};

impl App {
    pub(in crate::app) fn bind_sync(&self) {
        let core = &self.workspace.core;
        let vault = self.workspace.root.clone().and_then(|root| core.ui_state.workspace(&root).map(|known| (root, known.sync)));
        core.sync.set_vault(vault, crate::dates::offset_seconds());
    }

    pub(super) fn start_index(&mut self) {
        self.bind_sync();
        let Some(root) = self.workspace.root.clone() else { return };
        let core = Arc::clone(&self.workspace.core);
        self.own(jobs::detach("индекс базы", move || {
            let canonical = aquilum_core::search::paths::canonical_path(&root);
            if let Err(error) = core.watcher.watch(&canonical) {
                report!("наблюдение за базой не запущено: {error}");
            }
            if let Err(error) = core.search.prepare(&root.to_string_lossy()) {
                report!("индекс базы не подготовлен: {error:?}");
            }
        }));
    }

    pub(super) fn panel_visible(&self) -> bool {
        self.visible_panels().1
    }

    pub(super) fn panel_methods(&self) -> Vec<Method> {
        Method::enabled(&self.workspace.core.settings.get_config())
    }

    pub(super) fn panel_mode(&self) -> Mode {
        let mode = self.interface.panel_mode().and_then(Mode::from_key).unwrap_or(Mode::Backlinks);
        if mode == Mode::Analysis && self.panel_methods().is_empty() { Mode::Backlinks } else { mode }
    }

    fn panel_method(&self) -> Method {
        let methods = self.panel_methods();
        let stored = self.interface.analysis_method().and_then(Method::from_key).unwrap_or(Method::Bm25f);
        if methods.contains(&stored) { stored } else { methods.first().copied().unwrap_or(stored) }
    }

    pub(super) fn request_panel(&mut self, root: &mut RenderRoot) {
        self.panel_generation += 1;
        let key = self.tabs.active().path().map(ToOwned::to_owned).map(|path| (path, self.panel_mode(), self.panel_method()));
        let refresh = self.listing.is_some() && key.is_some() && key == self.panel_key && self.panel_visible();
        self.panel_key = key;
        if !refresh {
            self.listing = None;
        }
        if self.panel_mode() == Mode::History {
            self.update_mode_buttons(root);
            if self.panel_visible() {
                self.load_history(root);
            }
            return;
        }
        let document = self.tabs.active().path().map(ToOwned::to_owned);
        if self.panel_mode() == Mode::Outline {
            self.request_outline();
        } else if let (true, Some(workspace), Some(document)) = (self.panel_visible(), self.tree.root(), document) {
            let (mode, method) = (self.panel_mode(), self.panel_method());
            let text = match (mode, method) {
                (Mode::Analysis, Method::Wikixiv) => head(&crate::rope::Text(&self.text)).unwrap_or_default(),
                _ => String::new(),
            };
            let request = Request { generation: self.panel_generation, workspace: workspace.to_path_buf(), document, mode, method, text };
            let core = Arc::clone(&self.workspace.core);
            jobs::deliver("фон: панель ссылок", self.panel_tx.clone(), &self.workspace.wake, move || Some(links::run(&core, &request)));
        }
        if !refresh {
            self.render_panel(root);
        }
    }

    fn update_mode_buttons(&self, root: &mut RenderRoot) {
        let Some(chrome) = &self.chrome else { return };
        chrome.panel_parts.modes.set(root, self.panel_mode());
    }

    pub(super) fn render_panel(&mut self, root: &mut RenderRoot) {
        self.update_mode_buttons(root);
        let mode = self.panel_mode();
        if mode == Mode::History {
            self.render_history(root);
            return;
        }
        let Some(chrome) = &self.chrome else { return };
        let (body, bindings) = backlinks::body(mode, &self.panel_methods(), self.panel_method(), self.listing.as_ref());
        chrome.panel_parts.body.edit(root, |mut slot| Slot::set_child(&mut slot, body));
        self.panel_body = Some(bindings);
    }

    pub(super) fn on_panel_results(&mut self, root: &mut RenderRoot) {
        let latest: Option<Listing> = self.panel_rx.try_iter().filter(|l| l.generation == self.panel_generation).last();
        if let Some(listing) = latest {
            let kept = self.keep_rows(root, &listing);
            self.listing = Some(listing);
            if !kept {
                self.render_panel(root);
            }
        }
    }

    fn toggle_panel(&mut self, root: &mut RenderRoot) {
        if self.compact() {
            self.toggle_drawer(root, crate::interface::Side::Panel);
        } else {
            let open = !self.panel_visible();
            self.interface.set_right_open(open);
            if open && !self.panel_visible() {
                self.interface.set_sidebar_open(false);
            }
            self.apply_panels(root, true);
        }
        self.request_panel(root);
    }

    pub(super) fn on_panel_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Option<Outcome> {
        if self.on_drawer_action(root, id, action) {
            return Some(Outcome::default());
        }
        let chrome = self.chrome.as_ref()?;
        if action.downcast_ref::<Pressed>().is_some() {
            if id == chrome.panel_toggle {
                self.toggle_panel(root);
                return Some(Outcome::default());
            }
            if let Some(mode) = chrome.panel_parts.modes.pressed(id) {
                self.interface.set_panel_mode(mode.key());
                self.request_panel(root);
                return Some(Outcome::default());
            }
            if let Some(&(_, method)) = self.panel_body.as_ref()?.chips.iter().find(|(chip, _)| *chip == id) {
                self.interface.set_analysis_method(method.key());
                self.request_panel(root);
                return Some(Outcome::default());
            }
        }
        if let Some(ItemAction::Open { new_tab }) = action.downcast_ref::<ItemAction>()
            && let Some((_, target, _)) = self.panel_body.as_ref()?.items.iter().find(|(item, _, _)| *item == id)
        {
            let target = target.clone();
            let title = self.open_target(root, target, *new_tab);
            return Some(Outcome { title, ..Outcome::default() });
        }
        if let Some(&ItemAction::Menu(at)) = action.downcast_ref::<ItemAction>()
            && let Some((_, crate::links::Target::Note(path, _), _)) = self.panel_body.as_ref()?.items.iter().find(|(item, _, _)| *item == id)
        {
            let path = path.clone();
            self.open_file_menu(root, vec![path.clone()], path, false, at, None);
            return Some(Outcome::default());
        }
        if let Some(ItemAction::Hover(hovered)) = action.downcast_ref::<ItemAction>()
            && let Some((_, _, reasons)) = self.panel_body.as_ref()?.items.iter().find(|(item, _, _)| *item == id)
        {
            let terms = if *hovered { reasons.clone() } else { Vec::new() };
            if let Some(ids) = &self.note_ids {
                ids.body.edit(root, |mut ed| crate::ui::editor::TextEditor::set_hover_terms(&mut ed, terms));
            }
            return Some(Outcome::default());
        }
        None
    }

}
