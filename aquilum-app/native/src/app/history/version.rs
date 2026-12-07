use masonry::app::RenderRoot;

use super::{App, VersionCommand};
use crate::history::{self, Version};
use crate::i18n::t;
use aquilum_core::history::service::VersionView;
use crate::ui::backlinks;
use crate::ui::widgets::Slot;

impl App {
    pub(super) fn open_version(&mut self, root: &mut RenderRoot, version: Version) {
        self.opened_versions.insert(self.tabs.active_id(), version);
        self.version_notice = None;
        self.show_version(root);
        self.render_history(root);
    }

    pub(in crate::app) fn show_version(&mut self, root: &mut RenderRoot) -> bool {
        let Some(version) = self.opened_versions.get(&self.tabs.active_id()).cloned() else { return false };
        let Some(path) = self.tabs.active().path().map(ToOwned::to_owned) else { return false };
        let shown = history::view(&self.workspace.core, &path, &version.id);
        let (lines, notice, previous) = match &shown {
            Some(VersionView::Full(texts)) => (history::diff(texts.previous.as_deref(), &texts.text), self.version_notice.clone(), texts.previous.is_some()),
            Some(VersionView::Changes { hunks, previous }) => (history::hunk_lines(hunks), self.version_notice.clone(), *previous),
            None => (Vec::new(), Some(t("history.missing")), false),
        };
        let can_restore = shown.is_some() && !version.is_current;
        let (view, ids): (_, backlinks::VersionView) =
            backlinks::version_view(&history::heading(&version), previous, can_restore, &lines, notice.as_deref());
        let Some(chrome) = &self.chrome else { return false };
        chrome.version_page.edit(root, |mut slot| Slot::set_child(&mut slot, view));
        self.version_view = Some(ids);
        self.show_page(root, crate::ui::Page::Version);
        true
    }

    pub(in crate::app) fn drop_version(&mut self, root: &mut RenderRoot) {
        self.version_view = None;
        if let Some(chrome) = &self.chrome {
            chrome.version_page.edit(root, |mut slot| Slot::clear(&mut slot));
        }
    }

    pub(super) fn close_version(&mut self, root: &mut RenderRoot) {
        self.opened_versions.remove(&self.tabs.active_id());
        self.drop_version(root);
        self.show_page(root, crate::ui::Page::Note);
        self.render_history(root);
    }

    pub(super) fn run_version_command(&mut self, root: &mut RenderRoot, version: &Version, command: VersionCommand) {
        let Some(path) = self.tabs.active().path().map(ToOwned::to_owned) else { return };
        if let Some(note) = &mut self.note {
            note.flush(&self.workspace.core, &self.text);
        }
        let result = match command {
            VersionCommand::Restore => history::restore(&self.workspace.core, &path, version),
            VersionCommand::Revert => history::revert(&self.workspace.core, &path, version),
            VersionCommand::Rename => return,
        };
        match result {
            Ok(_) => {
                if let Some(note) = &mut self.note
                    && let Some(text) = note.reload()
                {
                    self.set_text(root, text);
                }
                if self.opened_versions.contains_key(&self.tabs.active_id()) {
                    self.close_version(root);
                }
                self.load_history(root);
            }
            Err(error) => {
                report!("история: {error:?}");
                self.version_notice = Some(t("history.actionFailed"));
                self.show_version(root);
            }
        }
    }
}
