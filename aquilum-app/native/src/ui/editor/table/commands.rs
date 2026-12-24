use super::model::{Align, Range2};
use super::session::{Outcome, Session};
use super::view::TableView;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Copy,
    RowAbove,
    RowBelow,
    ColumnLeft,
    ColumnRight,
    Merge,
    Unmerge,
    AlignLeft,
    AlignCenter,
    AlignRight,
    DeleteRow,
    DeleteColumn,
    DeleteTable,
}

impl Command {
    pub fn icon(self) -> crate::ui::icons::Icon {
        use crate::ui::icons;
        match self {
            Command::Copy => icons::COPY,
            Command::RowAbove | Command::RowBelow | Command::ColumnLeft | Command::ColumnRight => icons::PLUS,
            Command::Merge => icons::TABLE_MERGE,
            Command::Unmerge => icons::TABLE_SPLIT,
            Command::AlignLeft => icons::ALIGN_LEFT,
            Command::AlignCenter => icons::ALIGN_CENTER,
            Command::AlignRight => icons::ALIGN_RIGHT,
            Command::DeleteRow | Command::DeleteColumn | Command::DeleteTable => icons::TRASH,
        }
    }

    pub fn group(self) -> u8 {
        match self {
            Command::Copy => 0,
            Command::RowAbove | Command::RowBelow | Command::ColumnLeft | Command::ColumnRight => 1,
            Command::DeleteRow | Command::DeleteColumn | Command::DeleteTable => 2,
            Command::Merge | Command::Unmerge | Command::AlignLeft | Command::AlignCenter | Command::AlignRight => 3,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Command::Copy => "editor.table.copy",
            Command::RowAbove => "editor.table.rowAbove",
            Command::RowBelow => "editor.table.rowBelow",
            Command::ColumnLeft => "editor.table.columnLeft",
            Command::ColumnRight => "editor.table.columnRight",
            Command::Merge => "editor.table.merge",
            Command::Unmerge => "editor.table.unmerge",
            Command::AlignLeft => "editor.table.alignLeft",
            Command::AlignCenter => "editor.table.alignCenter",
            Command::AlignRight => "editor.table.alignRight",
            Command::DeleteRow => "editor.table.deleteRow",
            Command::DeleteColumn => "editor.table.deleteColumn",
            Command::DeleteTable => "editor.table.deleteTable",
        }
    }
}

impl Session {
    pub fn context(&mut self, view: &TableView, r: usize, c: usize, strip: Option<Range2>) -> Vec<(Command, bool)> {
        let wanted = strip.unwrap_or(Range2::cell(r, c));
        if !self.range.is_some_and(|g| g.contains(wanted.top, wanted.left) && g.contains(wanted.bottom, wanted.right)) {
            let (r, c) = view.model.anchor(r, c);
            self.active = None;
            self.range = Some(strip.unwrap_or_else(|| view.model.region(r, c)));
        }
        self.menu_cell = Some((r, c));
        let model = &view.model;
        let range = self.range.unwrap_or(Range2::cell(r, c));
        let align = model.aligns.get(c).copied().flatten();
        vec![
            (Command::Copy, true),
            (Command::RowAbove, true),
            (Command::RowBelow, true),
            (Command::ColumnLeft, true),
            (Command::ColumnRight, true),
            (Command::DeleteRow, model.rows() > 2),
            (Command::DeleteColumn, model.cols() > 1),
            (Command::DeleteTable, true),
            (Command::Merge, !range.single() && model.can_merge(range) && model.merge_at(range.top, range.left) != Some(range)),
            (Command::Unmerge, model.merge_at(r, c).is_some()),
            (Command::AlignLeft, align != Some(Align::Left)),
            (Command::AlignCenter, align != Some(Align::Center)),
            (Command::AlignRight, align != Some(Align::Right)),
        ]
    }

    pub fn run(&mut self, view: &TableView, command: Command) -> Outcome {
        let Some((r, c)) = self.menu_cell.take() else { return Outcome::None };
        let mut model = view.model.clone();
        let (ar, ac) = model.anchor(r, c);
        let resume = match command {
            Command::Copy => return Outcome::Copy(view.model.serialize()),
            Command::RowAbove | Command::RowBelow | Command::ColumnLeft | Command::ColumnRight => {
                let range = self.range.unwrap_or(Range2::cell(r, c));
                let (top, bottom) = if range.top == 0 && range.bottom + 1 == model.rows() { (r, r) } else { (range.top, range.bottom) };
                let (left, right) = if range.left == 0 && range.right + 1 == model.cols() { (c, c) } else { (range.left, range.right) };
                match command {
                    Command::RowAbove => model.insert_row(top, top),
                    Command::RowBelow => model.insert_row(bottom + 1, bottom),
                    Command::ColumnLeft => model.insert_col(left, left),
                    _ => model.insert_col(right + 1, right),
                }
                match command {
                    Command::RowAbove => (top, c),
                    Command::RowBelow => (bottom + 1, c),
                    Command::ColumnLeft => (r, left),
                    _ => (r, right + 1),
                }
            }
            Command::Merge => {
                let Some(range) = self.range else { return Outcome::None };
                if !model.merge(range) {
                    return Outcome::None;
                }
                (range.top, range.left)
            }
            Command::Unmerge => {
                model.unmerge(r, c);
                (ar, ac)
            }
            Command::AlignLeft | Command::AlignCenter | Command::AlignRight => {
                let align = match command {
                    Command::AlignLeft => Align::Left,
                    Command::AlignCenter => Align::Center,
                    _ => Align::Right,
                };
                model.set_align(ac, Some(align));
                (0, ac)
            }
            Command::DeleteRow => {
                if !model.delete_row(r) {
                    return Outcome::None;
                }
                (r.min(model.rows() - 1), c.min(model.cols() - 1))
            }
            Command::DeleteColumn => {
                if !model.delete_col(c) {
                    return Outcome::None;
                }
                (r.min(model.rows() - 1), c.min(model.cols() - 1))
            }
            Command::DeleteTable => return Outcome::Remove,
        };
        let end = model.value(resume.0, resume.1).len();
        self.enter(model.anchor(resume.0, resume.1), (end, end));
        Outcome::Write(model)
    }
}
