mod command;
pub mod menu;
pub mod suggest;

pub use command::EditorCommand;

use masonry::app::RenderRoot;
use masonry::core::WidgetId;
use masonry::kurbo::{Axis, Point, Rect};

use super::file_menu::FileCommand;
use super::{App, MenuCommand, Popup, jobs};
use crate::i18n::t;
use crate::ui::editor::resolve::Request;
use crate::ui::editor::TextEditor;
use crate::ui::menu::{Entry, Menu, Row};
use crate::ui::viewer::Viewer;
use crate::ui::widgets::beside;

impl App {
    pub(in crate::app) fn on_editor_request(&mut self, root: &mut RenderRoot, request: Request) -> bool {
        match request {
            Request::TableMenu { at, commands } => self.open_table_menu(root, at, commands),
            Request::FileMenu { file, at } => {
                let commands = FileCommand::embedded(self.pin_offer(&file));
                self.show_file_menu(root, commands, vec![file.clone()], file, at, None);
            }
            Request::Suggest(view) => self.show_suggest(root, view),
            Request::Commands { editor, caret, slash } => self.open_commands(root, editor, caret, slash),
            Request::Read { file, page: None } => return self.open_in(root, file, true),
            Request::Read { file, page } => self.open_reader(root, super::reader::Opening { file, page, quote: None }),
            Request::ToggleTask { target, line } => self.toggle_task_in_file(root, &target, line),
            Request::View(image, path) => self.open_viewer(root, Viewer::image(image, path)),
            Request::Watch { video, editor } => self.open_viewer(root, Viewer::video(video, editor)),
            Request::LinkTitle { editor, placeholder, url } => {
                jobs::deliver("заголовок ссылки", self.titles_tx.clone(), &self.workspace.wake, move || Some((editor, placeholder, aquilum_core::link_title::fetch::page_title(&url))));
            }
            Request::Open { target, wiki, new_tab } => {
                let target = if wiki { crate::links::Target::Wiki(target) } else { crate::links::Target::Url(target) };
                return self.open_target(root, target, new_tab);
            }
        }
        false
    }

    pub(in crate::app) fn on_link_titles(&mut self, root: &mut RenderRoot) {
        while let Ok((editor, placeholder, title)) = self.titles_rx.try_recv() {
            root.edit_widget(editor, |mut w| TextEditor::resolve_link_title(&mut w.downcast(), &placeholder, &title));
        }
    }

    fn toggle_task_in_file(&mut self, root: &mut RenderRoot, target: &str, line: usize) {
        let Some(vault) = self.tree.root() else { return };
        let path = vault.join(target);
        if self.change_note(root, &path, aquilum_core::history::Source::Me, |text| toggle_task_line(text, line))
            && let Some(embeds) = &self.embeds
        {
            embeds.forget_queries();
        }
    }

    fn open_viewer(&mut self, root: &mut RenderRoot, viewer: masonry::core::NewWidget<Viewer>) {
        self.show_layer(root, viewer, Point::ORIGIN, |layer| Popup::Viewer { layer });
    }

    pub(in crate::app) fn show_layer(&mut self, root: &mut RenderRoot, widget: masonry::core::NewWidget<impl masonry::core::Widget + ?Sized>, at: Point, popup: impl FnOnce(WidgetId) -> Popup) {
        let layer = widget.id();
        root.add_layer(widget, at);
        root.focus_on(Some(layer));
        self.popup = Some(popup(layer));
    }

    pub(in crate::app) fn show_menu(&mut self, root: &mut RenderRoot, menu: masonry::core::NewWidget<Menu>, trigger: Rect, popup: impl FnOnce(WidgetId) -> Popup) {
        let layer = menu.id();
        self.show_layer(root, menu, Point::ZERO, popup);
        self.place_layer(root, layer, trigger);
    }

    pub(in crate::app) fn show_commands(&mut self, root: &mut RenderRoot, title: &str, trigger: Rect, items: impl IntoIterator<Item = (Row<u8>, MenuCommand)>) {
        let (rows, commands): (Vec<_>, Vec<_>) = items.into_iter().unzip();
        self.show_menu(root, Menu::entries(&t(title), &Entry::grouped(&rows)), trigger, |layer| Popup::Menu { layer, commands });
    }

    pub(in crate::app) fn place_layer(&self, root: &mut RenderRoot, layer: WidgetId, trigger: Rect) {
        let wanted = root.get_widget(layer).map(|w| w.downcast::<Menu>().map_or_else(|| w.ctx().bounding_box().size(), |menu| menu.inner().wanted()));
        if let Some(size) = wanted {
            let room = self.room();
            let (at, height) = beside(trigger, size, room, Axis::Vertical, false);
            root.edit_widget(layer, |mut w| {
                if let Some(mut menu) = w.try_downcast::<Menu>() {
                    Menu::set_max_height(&mut menu, height);
                    Menu::set_room(&mut menu, room - at.to_vec2(), trigger);
                }
            });
            root.reposition_layer(layer, at);
        }
    }

    pub(in crate::app) fn replace_menu(&self, root: &mut RenderRoot) {
        self.place_suggest(root);
        let (Some(Popup::FileMenu(crate::app::file_menu::FileMenu { layer, .. })) | Some(Popup::Menu { layer, .. })) = &self.popup else { return };
        let trigger = root.get_widget(*layer).and_then(|w| w.downcast::<Menu>()?.inner().trigger());
        if let Some(trigger) = trigger {
            self.place_layer(root, *layer, trigger);
        }
    }
}

fn toggle_task_line(text: &dyn aquilum_core::text::content::Content, line: usize) -> super::note_page::text::Change {
    let index = line.checked_sub(1)?;
    let mut pages = aquilum_core::search::pages::Pages::of(text);
    while let Some(page) = pages.next().ok()? {
        let mut at = page.start;
        for (number, current) in (page.start_line..).zip(page.text.split_inclusive('\n')) {
            let current = current.strip_suffix('\n').unwrap_or(current);
            if number == index {
                return Some((at..at + current.len(), aquilum_core::markdown::list::toggle_task(current)?));
            }
            at += current.len() + 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn toggles_task_lines() {
        let toggled = |text: &str, line| {
            let mut rope = crop::Rope::from(text);
            let (range, insert) = super::toggle_task_line(&crate::rope::Text(&rope), line)?;
            rope.replace(range, &insert);
            Some(rope.to_string())
        };
        assert_eq!(toggled("a\n- [ ] дело", 2).as_deref(), Some("a\n- [x] дело"));
        assert_eq!(toggled("\t1. [x] b", 1).as_deref(), Some("\t1. [ ] b"));
        assert_eq!(toggled("просто текст", 1), None);
    }
}
