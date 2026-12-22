use masonry::app::RenderRoot;
use masonry::core::NewWidget;
use masonry::widgets::Flex;

use super::FileTree;
use crate::i18n::t;
use crate::ui::icons;
use crate::ui::scroll::ScrollArea;
use crate::ui::widgets::Modes;

impl FileTree {
    pub fn modes(&mut self) -> NewWidget<Flex> {
        let entries = [(false, icons::FOLDER, t("fileTree.files")), (true, icons::BOOKMARK, t("fileTree.bookmarks"))];
        let (row, modes) = Modes::row(entries, self.model.bookmarks());
        self.modes = Some(modes);
        row
    }

    pub fn show_bookmarks(&mut self, root: &mut RenderRoot, shown: bool) {
        if shown == self.model.bookmarks() {
            return;
        }
        self.keep_offset();
        self.model.show_bookmarks(shown);
        self.save();
        self.rewind(root);
        if let Some(modes) = &self.modes {
            modes.set(root, shown);
        }
    }

    pub(super) fn rewind(&mut self, root: &mut RenderRoot) {
        let offset = if self.model.filtering() { 0.0 } else { self.memory.state().offsets[usize::from(self.model.bookmarks())] };
        (self.first, self.offset) = (Self::first_near(offset), offset);
        self.refresh(root);
        if let Some(scroll) = self.scroll {
            scroll.edit(root, |mut scroll| ScrollArea::set_offset(&mut scroll, offset));
        }
    }
}
