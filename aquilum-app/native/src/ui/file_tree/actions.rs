use std::path::PathBuf;

use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::Point;

use super::model::Modifiers;
use super::pinned::Unpin;
use super::row::RowAction;
use super::{FileTree, Press, TreeAction};
use crate::ui::editor::TextAction;
use crate::ui::scroll::Scrolled;
use crate::ui::widgets::Pressed;

impl FileTree {
    pub fn on_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Option<TreeAction> {
        if let Some(Scrolled(offset)) = action.downcast_ref::<Scrolled>() {
            if self.scroll.is_some_and(|s| s.id() == id) {
                self.offset = *offset;
                self.show_rows_from(root, *offset);
                self.update_pins(root);
            }
            return None;
        }
        if let Some(Unpin(index)) = action.downcast_ref::<Unpin>() {
            if self.model.press(*index, Modifiers::default()).is_some() {
                self.save();
                self.show_row(root, Some(*index));
            }
            return None;
        }
        if let Some(shown) = self.modes.as_ref().and_then(|modes| modes.pressed(id)) {
            if action.downcast_ref::<Pressed>().is_some() {
                self.show_bookmarks(root, shown);
            }
            return None;
        }
        if Some(id) == self.create_button && action.downcast_ref::<Pressed>().is_some() {
            return Some(TreeAction::CreateNote);
        }
        if let Some(toolbar) = self.toolbar
            && action.downcast_ref::<Pressed>().is_some()
        {
            if id == toolbar.collapse {
                if self.model.toggle_all() {
                    self.save();
                    self.first = Self::first_near(self.offset);
                    self.refresh(root);
                }
                return None;
            }
            if id == toolbar.clear.id() {
                self.filter(root, "");
                root.focus_on(Some(toolbar.filter.id()));
                return None;
            }
            let folder = self.model.target_folder();
            if id == toolbar.new_note {
                return folder.map(|folder| TreeAction::NewNote { folder });
            }
            if id == toolbar.new_folder {
                return folder.map(|folder| TreeAction::NewFolder { folder });
            }
            if id == toolbar.sort {
                return Some(TreeAction::SortMenu { button: id });
            }
        }
        if let Some(text) = action.downcast_ref::<TextAction>() {
            if self.toolbar.is_some_and(|toolbar| toolbar.filter.id() == id) {
                return match text {
                    TextAction::Changed(query) => {
                        self.set_filter(root, query);
                        None
                    }
                    TextAction::Cancelled => {
                        self.filter(root, "");
                        None
                    }
                    _ => None,
                };
            }
            return match text {
                TextAction::Changed(name) => {
                    self.name_taken(root, name);
                    None
                }
                TextAction::Entered(name) if !self.name_taken(root, name) => self.commit_rename(root, name),
                TextAction::Cancelled => {
                    self.model.stop_rename();
                    self.refresh(root);
                    None
                }
                _ => None,
            };
        }
        self.on_row_action(root, id, action.downcast_ref::<RowAction>()?)
    }

    fn on_row_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &RowAction) -> Option<TreeAction> {
        match action {
            RowAction::DragMove(at) => return self.drag_to(root, *at),
            RowAction::Drop(at) => {
                at.map(|at| self.drag_to(root, at));
                return self.drop(root, at.is_some());
            }
            _ => {}
        }
        let index = self.first + self.row_ids.iter().position(|&row| row == id)?;
        let name = self.model.renaming().and(self.rename).and_then(|field| field.get(root)).map(|field| field.inner().text());
        let renamed = name.and_then(|name| self.commit_rename(root, &name));
        let then = self.row_action(root, index, action);
        match renamed {
            Some(TreeAction::Rename { from, to, .. }) => Some(TreeAction::Rename { from, to, then: then.map(Box::new) }),
            _ => then,
        }
    }

    fn row_action(&mut self, root: &mut RenderRoot, index: usize, action: &RowAction) -> Option<TreeAction> {
        let modifiers = match action {
            RowAction::Press(modifiers) => *modifiers,
            RowAction::DragStart(at) => {
                self.drop(root, false);
                self.start_drag(root, index, *at);
                return None;
            }
            RowAction::DragMove(_) | RowAction::Drop(_) => return None,
            RowAction::ContextMenu(at) => return self.context_menu(root, index, *at),
        };
        match self.model.press(index, modifiers)? {
            Press::Rebuild => {
                self.save();
                self.refresh(root);
                None
            }
            Press::Open { path, new_tab } => Some(TreeAction::Open { path, new_tab }),
        }
    }

    fn context_menu(&mut self, root: &mut RenderRoot, index: usize, at: Point) -> Option<TreeAction> {
        let row = self.model.rows()[index].clone();
        let targets = self.model.focus(index);
        self.refresh(root);
        Some(TreeAction::ContextMenu { targets, clicked: row.path, folder: row.folder, at })
    }

    pub fn empty_menu(&self, root: &RenderRoot, at: Point) -> Option<TreeAction> {
        let clicked = self.model.root()?.to_path_buf();
        let area = root.get_widget(self.scroll?.id())?.ctx().bounding_box();
        let rows = self.row_ids.last().and_then(|&row| root.get_widget(row)).map_or(f64::MIN, |row| row.ctx().bounding_box().y1);
        (area.contains(at) && at.y > rows).then(|| TreeAction::ContextMenu { targets: Vec::new(), clicked, folder: true, at })
    }

    pub fn start_rename(&mut self, root: &mut RenderRoot, path: PathBuf) {
        let shown = self.model.rows().iter().any(|row| !row.folder && row.path == path && path.file_name().is_some_and(|name| *name == *row.name));
        let stem = path.file_stem().filter(|_| shown && path.extension().is_some()).map(|stem| stem.to_string_lossy().len());
        self.model.start_rename(path);
        self.rename = None;
        self.refresh(root);
        if let Some(field) = self.rename {
            field.focus_all(root);
            if let Some(stem) = stem {
                field.edit(root, |mut name| crate::ui::editor::TextEditor::select_byte_range(&mut name, 0, stem));
            }
        }
    }

    fn name_taken(&self, root: &mut RenderRoot, input: &str) -> bool {
        let (Some(field), Some(from)) = (self.rename, self.model.renaming()) else { return false };
        field.taken(root, from, crate::file_ops::rename_target(from, input))
    }

    fn commit_rename(&mut self, root: &mut RenderRoot, input: &str) -> Option<TreeAction> {
        let from = self.model.renaming()?.to_path_buf();
        self.model.stop_rename();
        let Some((to, _)) = crate::file_ops::rename_target(&from, input).filter(|(to, _)| !crate::file_ops::taken(&from, to)) else {
            self.refresh(root);
            return None;
        };
        Some(TreeAction::Rename { from, to, then: None })
    }
}
