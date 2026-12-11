use std::path::PathBuf;

use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, NewWidget, Widget};
use uuid::Uuid;

use crate::app::{App, Outcome};
use crate::tabs::Book;
use crate::ui::Page;
use crate::ui::handle::Handle;
use crate::ui::note::bar::Bar;
use crate::ui::viewer::{Viewer, ViewerAction};
use crate::ui::widgets::Slot;

pub(in crate::app) struct MediaTab {
    pub(super) tab: Uuid,
    pub(super) file: PathBuf,
    pub(in crate::app) view: Handle<Viewer>,
    pub(in crate::app) bar: Bar,
}

impl App {
    pub(super) fn show_media(&mut self, root: &mut RenderRoot, tab: Uuid, book: &Book) -> bool {
        let view = Viewer::tab(book.file.clone());
        let handle = Handle::of(&view);
        let Some(bar) = self.reader_page(root, view, &book.label(), "fileTree.fileActions") else { return false };
        self.viewer = Some(MediaTab { tab, file: book.file.clone(), view: handle, bar });
        true
    }

    pub(super) fn reader_page(&mut self, root: &mut RenderRoot, view: NewWidget<impl Widget>, name: &str, actions: &str) -> Option<Bar> {
        let id = view.id();
        let actions = crate::i18n::t(actions);
        let (page, bar) = crate::ui::note::bar::page(view, self.bar_head(name, Some(&actions)));
        self.chrome.as_ref()?.reader_page.edit(root, |mut slot| Slot::set_child(&mut slot, page));
        self.show_page(root, Page::Reader);
        root.focus_on(Some(id));
        Some(bar)
    }

    pub(super) fn on_media_action(&mut self, root: &mut RenderRoot, action: &ErasedAction) -> Outcome {
        if let Some(ViewerAction::Full(request)) = action.downcast_ref::<ViewerAction>() {
            self.on_editor_request(root, request.clone());
        }
        Outcome::default()
    }
}
