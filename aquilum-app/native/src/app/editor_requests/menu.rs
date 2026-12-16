use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::{Point, Rect};

use super::super::{App, MenuCommand, Popup};
use crate::frontmatter;
use crate::i18n::t;
use crate::ui::editor::{ContextMenu, TableCommand, TextAction, TextEditor, slash};
use crate::ui::icons;
use crate::ui::menu::{Entry, Menu, MenuChoice};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditorCommand {
    Cut,
    Copy,
    Paste,
    SelectAll,
    UploadImage,
    InsertBook,
    InsertDocument,
    InsertTable,
    InsertFrontmatter,
}

const SELECTED: &[EditorCommand] = &[EditorCommand::Cut, EditorCommand::Copy, EditorCommand::Paste, EditorCommand::SelectAll];
const CARET: &[EditorCommand] = &[
    EditorCommand::Paste,
    EditorCommand::SelectAll,
    EditorCommand::UploadImage,
    EditorCommand::InsertBook,
    EditorCommand::InsertDocument,
    EditorCommand::InsertTable,
    EditorCommand::InsertFrontmatter,
];
const MEDIA: &[EditorCommand] = &[EditorCommand::Paste, EditorCommand::SelectAll, EditorCommand::UploadImage];
const PLAIN: &[EditorCommand] = &[EditorCommand::Paste, EditorCommand::SelectAll];

impl EditorCommand {
    fn entry(self) -> (String, icons::Icon) {
        match self {
            EditorCommand::Cut => (t("common.cut"), icons::SCISSORS),
            EditorCommand::Copy => (t("common.copy"), icons::COPY),
            EditorCommand::Paste => (t("common.paste"), icons::CLIPBOARD),
            EditorCommand::SelectAll => (t("common.selectAll"), icons::TEXT_SELECT),
            EditorCommand::UploadImage => (t("editor.uploadImage"), icons::UPLOAD),
            EditorCommand::InsertBook => (t("editor.insertBook"), icons::BOOK_OPEN),
            EditorCommand::InsertDocument => (t("editor.insertDocument"), icons::FILE_TEXT),
            EditorCommand::InsertTable => (t("editor.insertTable"), icons::TABLE),
            EditorCommand::InsertFrontmatter => (t("editor.insertFrontmatter"), icons::TAG),
        }
    }
}

impl App {
    pub(in crate::app) fn open_table_menu(&mut self, root: &mut RenderRoot, at: Point, commands: Vec<(TableCommand, bool)>) {
        let labels: Vec<String> = commands.iter().map(|(c, _)| t(c.label_key())).collect();
        let entries: Vec<Entry<'_>> = commands.iter().zip(&labels).map(|((c, enabled), label)| Entry { label, icon: Some(c.icon()), disabled: !enabled, divided: c.divided() }).collect();
        let menu = Menu::entries(&t("editor.table.menuAria"), &entries);
        let commands = commands.into_iter().map(|(c, _)| MenuCommand::Table(c)).collect();
        self.show_menu(root, menu, Rect::from_points(at, at), |layer| Popup::Menu { layer, commands });
    }

    pub(in crate::app) fn open_commands(&mut self, root: &mut RenderRoot, editor: WidgetId, caret: Rect, slash: usize) {
        let Some(widget) = root.get_widget(editor).and_then(|w| w.downcast::<TextEditor>()).filter(|w| w.inner().slash_waits(slash)) else { return };
        let transform = widget.ctx().window_transform();
        let offered: Vec<usize> = (0..slash::ALL.len()).filter(|&index| widget.inner().offers(&slash::ALL[index])).collect();
        let labels: Vec<String> = offered.iter().map(|&index| slash::ALL[index].name()).collect();
        let entries: Vec<Entry<'_>> = labels.iter().map(|label| Entry { label, icon: None, disabled: false, divided: false }).collect();
        let menu = Menu::searchable(&t("editor.commands"), &entries, &t("editor.findCommand"));
        let field = menu.widget.search_field();
        let commands = offered.into_iter().map(|index| MenuCommand::Slash { editor, slash, index }).collect();
        self.show_menu(root, menu, transform.transform_rect_bbox(caret), |layer| Popup::Menu { layer, commands });
        root.focus_on(field);
    }

    pub(in crate::app) fn slash_command(&mut self, root: &mut RenderRoot, editor: WidgetId, slash: usize, index: usize) {
        if root.has_widget(editor) {
            root.focus_on(Some(editor));
            root.edit_widget(editor, |mut w| TextEditor::run_command(&mut w.downcast(), slash, &slash::ALL[index]));
        }
    }

    pub(in crate::app) fn leave_commands(&mut self, root: &mut RenderRoot, layer: WidgetId, commands: &[MenuCommand], query: &str) {
        root.remove_layer(layer);
        if let Some(&MenuCommand::Slash { editor, .. }) = commands.first()
            && root.has_widget(editor)
        {
            root.focus_on(Some(editor));
            root.edit_widget(editor, |mut w| TextEditor::insert_text(&mut w.downcast(), query));
        }
    }

    pub fn menu_key(&mut self, root: &mut RenderRoot, key: &masonry::core::keyboard::Key, modifiers: masonry::core::keyboard::Modifiers) -> Option<super::super::Outcome> {
        use crate::ui::keymap::{self, Command, Scope};
        let Some(Popup::Menu { layer, commands }) = &self.popup else { return None };
        let (layer, slash) = (*layer, matches!(commands.first(), Some(MenuCommand::Slash { .. })));
        match keymap::command(&[Scope::List, Scope::Dialog], key, modifiers)? {
            command @ (Command::ListNext | Command::ListPrevious) if Menu::chosen(root, layer).is_some() => Menu::step(root, layer, command == Command::ListNext),
            Command::ListOpen => {
                let item = Menu::chosen(root, layer)?;
                let Some(Popup::Menu { commands, .. }) = self.popup.take() else { return None };
                return Some(self.menu_choice(root, layer, &commands, item));
            }
            Command::Close if slash => {
                let query = Menu::query(root, layer).unwrap_or_default();
                let Some(Popup::Menu { commands, .. }) = self.popup.take() else { return None };
                self.leave_commands(root, layer, &commands, &query);
            }
            _ => return None,
        }
        Some(super::super::Outcome::default())
    }

    pub(in crate::app) fn table_command(&mut self, root: &mut RenderRoot, command: TableCommand) {
        if let Some(ids) = &self.note_ids {
            let body = ids.body.id();
            root.focus_on(Some(body));
            ids.body.edit(root, |mut editor| TextEditor::table_command(&mut editor, command));
        }
    }

    pub(in crate::app) fn close_editor_menu(&mut self, root: &mut RenderRoot) {
        if let Some(editor) = self.remove_editor_menu(root)
            && root.get_widget(editor).is_some()
        {
            root.edit_widget(editor, |mut w| TextEditor::menu_closed(&mut w.downcast()));
        }
    }

    fn remove_editor_menu(&mut self, root: &mut RenderRoot) -> Option<WidgetId> {
        let (layer, editor, _) = self.editor_menu.take()?;
        root.remove_layer(layer);
        Some(editor)
    }

    fn show_editor_menu(&mut self, root: &mut RenderRoot, editor: WidgetId, menu: Option<ContextMenu>) {
        let Some(menu) = menu else {
            self.remove_editor_menu(root);
            return;
        };
        let commands = match (menu.selected, menu.inserts, menu.media) {
            (true, ..) => SELECTED,
            (false, true, _) => CARET,
            (false, false, true) => MEDIA,
            (false, false, false) => PLAIN,
        };
        let keep_at = match self.editor_menu {
            Some((layer, shown, current)) if shown == editor && current == commands => {
                return self.place_layer(root, layer, menu.around);
            }
            Some((layer, shown, _)) if shown == editor => root.get_widget(layer).map(|w| w.ctx().bounding_box().origin()),
            _ => None,
        };
        self.remove_editor_menu(root);
        let has_frontmatter = self.has_frontmatter();
        let labels: Vec<(String, icons::Icon)> = commands.iter().map(|command| command.entry()).collect();
        let entries: Vec<Entry<'_>> = commands.iter().zip(&labels).map(|(&command, (label, icon))| Entry { label, icon: Some(*icon), disabled: command == EditorCommand::InsertFrontmatter && has_frontmatter, divided: false }).collect();
        let widget = Menu::holding(Menu::entries(&t("editor.actions"), &entries), editor);
        let layer = widget.id();
        root.add_layer(widget, keep_at.unwrap_or(Point::ZERO));
        self.editor_menu = Some((layer, editor, commands));
        if keep_at.is_none() {
            self.place_layer(root, layer, menu.around);
        }
    }

    pub(in crate::app) fn on_editor_menu(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> bool {
        if let Some(TextAction::Menu(menu)) = action.downcast_ref::<TextAction>() {
            self.show_editor_menu(root, id, *menu);
            return true;
        }
        let Some((layer, editor, commands)) = self.editor_menu else { return false };
        if !root.get_widget(layer).is_some_and(|menu| menu.find_widget_by_id(id).is_some()) {
            return false;
        }
        if let Some(MenuChoice::Item(index)) = action.downcast_ref::<MenuChoice>() {
            let command = commands.get(*index).copied();
            if command != Some(EditorCommand::SelectAll) {
                self.close_editor_menu(root);
            }
            if let Some(command) = command {
                self.editor_command(root, editor, command);
            }
        }
        true
    }

    #[cfg(any(target_os = "android", test))]
    pub fn text_command(&mut self, root: &mut RenderRoot, editor: WidgetId, command: crate::ui::keymap::Command) {
        use crate::ui::keymap::Command;
        let command = match command {
            Command::Cut => EditorCommand::Cut,
            Command::Copy => EditorCommand::Copy,
            Command::SelectAll => EditorCommand::SelectAll,
            Command::Paste | Command::PastePlain => {
                self.paste(root, command == Command::PastePlain);
                return;
            }
            _ => return,
        };
        self.editor_command(root, editor, command);
    }

    fn editor_command(&mut self, root: &mut RenderRoot, editor: WidgetId, command: EditorCommand) {
        let edit = |root: &mut RenderRoot, change: &dyn Fn(&mut masonry::core::WidgetMut<'_, TextEditor>)| root.edit_widget(editor, |mut w| change(&mut w.downcast()));
        match command {
            EditorCommand::Cut | EditorCommand::Copy => edit(root, &|e| TextEditor::to_clipboard(e, command == EditorCommand::Cut)),
            EditorCommand::Paste => {
                self.paste(root, false);
            }
            EditorCommand::SelectAll => edit(root, &TextEditor::select_everything),
            EditorCommand::UploadImage => self.pick_image(super::super::book::Picked::Attachment),
            EditorCommand::InsertBook => edit(root, &|e| TextEditor::insert_text(e, "> [!book] [[Название книги]]\n")),
            EditorCommand::InsertDocument => self.pick_document(),
            EditorCommand::InsertTable => edit(root, &TextEditor::insert_table),
            EditorCommand::InsertFrontmatter => {
                if !self.has_frontmatter() {
                    let mut text = self.text.clone();
                    text.insert(0, frontmatter::template(&[(frontmatter::TAGS, "[]")]));
                    self.commit_text(root, text);
                }
            }
        }
    }
}
