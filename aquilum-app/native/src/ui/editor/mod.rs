mod caret;
pub mod change;
mod document;
mod embed;
mod grip;
mod highlight;
mod history;
mod markdown;
pub mod resolve;
mod table;
mod rename;
mod sheet;
pub mod slash;
mod widget;

#[cfg(test)]
mod tests;

pub use rename::rename_editor;
pub use table::{Command as TableCommand, is_meta};
pub use embed::media::media_line;
pub use embed::trim;
pub use change::Change;
pub use widget::{Search, Smart, Status, TextEditor};
#[cfg(any(target_os = "android", test))]
pub use widget::is_bare_url;

#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub range: std::ops::Range<usize>,
    pub inserted: usize,
    pub head: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextAction {
    Changed(String),
    Edited(Vec<Edit>),
    Outside(Vec<(std::ops::Range<usize>, String)>),
    Entered(String),
    Cancelled,
    Page { down: bool, extend: bool },
    Line { down: bool },
    Menu(Option<ContextMenu>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextMenu {
    pub around: masonry::kurbo::Rect,
    pub selected: bool,
    pub inserts: bool,
    pub media: bool,
}
