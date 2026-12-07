use std::path::{Path, PathBuf};

use aquilum_core::Core;
use aquilum_core::ui_state::models::{GraphCameraState, OpenSessionInput, SaveStateBatchInput, SessionStateInput, TabKind, TabState, ViewStateInput};
use uuid::Uuid;

use crate::tabs::{Book, Content, Tab, Tabs};

const WINDOW_ID: &str = "main";
const PANE_ID: &str = "main";

pub struct Session {
    root: PathBuf,
    workspace_id: Uuid,
    epoch: Uuid,
    sequence: i64,
    pub camera: Option<(f64, f64, f64)>,
}

impl Session {
    pub fn open(core: &Core, root: &Path) -> Option<(Session, Tabs)> {
        let workspace_id = core.ui_state.resolve_workspace(&root.to_string_lossy(), crate::dates::now_ms()).ok()?;
        let epoch = Uuid::new_v4();
        let input = OpenSessionInput { workspace_id, window_id: WINDOW_ID.into(), epoch, now_ms: crate::dates::now_ms() };
        let loaded = match core.ui_state.open_session(&input) {
            Ok(loaded) => loaded,
            Err(error) => {
                report!("сессия вкладок не открыта: {error:?}");
                return None;
            }
        };
        let mut stored = loaded.tabs;
        stored.sort_by_key(|tab| tab.position);
        let tabs = stored
            .into_iter()
            .filter_map(|tab| {
                let document = tab.relative_path.as_deref().map(|relative| crate::paths::absolute(root, relative)).filter(|path| path.is_file());
                let content = match tab.kind {
                    TabKind::Empty => Content::Empty,
                    TabKind::Document => Content::Note(document?),
                    TabKind::Graph => Content::Graph,
                    TabKind::Book => Content::Book(Box::new(stored_book(root, document?)?)),
                };
                Some(Tab { id: tab.tab_id, content, document_id: tab.document_id })
            })
            .collect();
        let camera = loaded.graph_camera.map(|c| (c.center_x, c.center_y, c.scale));
        let session = Session { root: root.to_path_buf(), workspace_id, epoch, sequence: 0, camera };
        Some((session, Tabs::restore(tabs, loaded.active_tab_id)))
    }

    pub fn save(&mut self, core: &Core, tabs: &mut Tabs) {
        let ids: Vec<Uuid> = tabs.tabs().iter().map(|t| t.id).collect();
        for id in ids {
            let Some(tab) = tabs.tab_mut(id) else { continue };
            if tab.document_id.is_some() {
                continue;
            }
            let Some(relative) = tab.document().and_then(|p| crate::paths::relative(&self.root, p)) else { continue };
            match core.ui_state.resolve_document(self.workspace_id, &relative) {
                Ok(document) => tab.document_id = Some(document),
                Err(error) => report!("заметка {relative} не записана в сессию: {error:?}"),
            }
        }
        let stored = tabs
            .tabs()
            .iter()
            .enumerate()
            .filter_map(|(position, tab)| {
                let kind = match &tab.content {
                    Content::Empty => TabKind::Empty,
                    Content::Graph => TabKind::Graph,
                    Content::Note(_) => TabKind::Document,
                    Content::Book(_) => TabKind::Book,
                };
                if matches!(kind, TabKind::Document | TabKind::Book) && tab.document_id.is_none() {
                    return None;
                }
                Some(TabState { tab_id: tab.id, document_id: tab.document_id, kind, position: position as i64 })
            })
            .collect::<Vec<_>>();
        let active = Some(tabs.active_id()).filter(|active| stored.iter().any(|tab| tab.tab_id == *active));
        let session = SessionStateInput { active_tab_id: active, tabs: Some(stored) };
        self.store(core, "сессия вкладок", Some(session), Vec::new(), None);
    }

    pub fn save_camera(&mut self, core: &Core, camera: (f64, f64, f64)) {
        self.camera = Some(camera);
        let camera = GraphCameraState { center_x: camera.0, center_y: camera.1, scale: camera.2 };
        self.store(core, "камера графа", None, Vec::new(), Some(camera));
    }

    fn store(&mut self, core: &Core, what: &str, session: Option<SessionStateInput>, views: Vec<ViewStateInput>, graph_camera: Option<GraphCameraState>) {
        self.sequence += 1;
        let batch = SaveStateBatchInput {
            workspace_id: self.workspace_id,
            window_id: WINDOW_ID.into(),
            epoch: self.epoch,
            sequence: self.sequence,
            now_ms: crate::dates::now_ms(),
            session,
            views,
            graph_camera,
        };
        if let Err(error) = core.ui_state.save_batch(&batch) {
            report!("{what} не сохранена: {error:?}");
        }
    }

    pub fn document(&self, core: &Core, path: &Path) -> Option<Uuid> {
        let relative = crate::paths::relative(&self.root, path)?;
        core.ui_state.resolve_document(self.workspace_id, &relative).ok()
    }

    pub fn save_view(&mut self, core: &Core, document: Uuid, anchor: i64, offset: f64) {
        let view = ViewStateInput {
            path: None,
            document_id: document,
            pane_id: PANE_ID.into(),
            cursor_anchor: Vec::new(),
            cursor_head: Vec::new(),
            fallback_anchor: 0,
            fallback_head: 0,
            scroll_anchor: Vec::new(),
            fallback_scroll_anchor: anchor.max(0),
            scroll_offset_px: offset,
            focused_surface: "editor".into(),
        };
        self.store(core, "позиция заметки", None, vec![view], None);
    }

    pub fn load_view(&self, core: &Core, document: Uuid) -> Option<(i64, f64)> {
        let view = core.ui_state.load_view(self.workspace_id, WINDOW_ID, document, PANE_ID).ok()??;
        Some((view.fallback_scroll_anchor, view.scroll_offset_px))
    }

    pub fn renamed(&self, core: &Core, tab: &Tab) {
        let (Some(document), Some(path)) = (tab.document_id, tab.document()) else { return };
        let Some(relative) = crate::paths::relative(&self.root, path) else { return };
        if let Err(error) = core.ui_state.rename_document(document, &relative) {
            report!("переименование {relative} не записано в сессию: {error:?}");
        }
    }
}

fn stored_book(root: &Path, page: PathBuf) -> Option<Book> {
    if !aquilum_core::search::paths::is_markdown(&page) {
        return Some(Book { file: page, page: None, target: None, quote: None });
    }
    let head = aquilum_core::files::document::read_head(&page).ok()?;
    let file = crate::vault_files::resolve(Some(root), crate::frontmatter::parse(&head)?.text(crate::frontmatter::BOOK_FILE)?).filter(|file| file.is_file())?;
    Some(Book { file, page: Some(page.clone()), target: Some(page), quote: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_survive_reopening() {
        let vault = crate::test_dir::tempdir();
        let data = crate::test_dir::tempdir();
        std::fs::create_dir(vault.path().join("Папка")).unwrap();
        std::fs::write(vault.path().join("Папка").join("a.md"), "").unwrap();
        std::fs::write(vault.path().join("b.md"), "").unwrap();
        std::fs::write(vault.path().join("книга.fb2"), "").unwrap();
        std::fs::write(vault.path().join("без заметки.pdf"), "").unwrap();
        std::fs::write(vault.path().join("Книга.md"), "---
Путь к файлу: книга.fb2
---
").unwrap();
        let core = Core::open(data.path(), std::sync::Arc::new(|_| {}));
        let (mut session, mut tabs) = Session::open(&core, vault.path()).unwrap();
        tabs.open(vault.path().join("Папка").join("a.md"));
        tabs.new_tab();
        tabs.open(vault.path().join("b.md"));
        tabs.new_tab();
        let active = tabs.active_id();
        tabs.open_graph();
        let book = stored_book(vault.path(), vault.path().join("Книга.md")).unwrap();
        tabs.open_book(Book { quote: Some("epubcfi(/6/2)".into()), ..book.clone() }, true);
        tabs.open_book(book.clone(), true);
        tabs.open_book(Book { file: vault.path().join("без заметки.pdf"), page: None, target: None, quote: None }, true);
        tabs.select(active);
        session.save(&core, &mut tabs);
        session.save_camera(&core, (1.5, -2.0, 30.0));
        drop(session);

        let (reopened, restored) = Session::open(&core, vault.path()).unwrap();
        let paths: Vec<_> = restored.tabs().iter().map(|t| t.path().map(Path::to_path_buf)).collect();
        assert_eq!(paths, [Some(vault.path().join("Папка").join("a.md")), Some(vault.path().join("b.md")), None, None, None, None]);
        assert!(restored.tabs()[3].is_graph());
        assert_eq!(restored.tabs()[4].book(), Some(&book), "вкладка книги не пережила перезапуск, а цитата не должна");
        assert_eq!(restored.tabs()[5].book().map(|book| (book.file.clone(), book.page.clone())), Some((vault.path().join("без заметки.pdf"), None)), "книга без заметки не пережила перезапуск");
        assert_eq!(reopened.camera, Some((1.5, -2.0, 30.0)));
        assert_eq!(restored.active_id(), active);
        core.shutdown();
    }
}
