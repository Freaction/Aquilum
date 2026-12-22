use super::Action;

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub label: String,
    pub action: Action,
    pub enabled: bool,
    pub icon: Option<ButtonIcon>,
    pub primary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ButtonIcon {
    Folder,
    Trash,
    Upload,
    Copy,
    Copied,
    More,
}

impl Button {
    pub(super) fn new(label: String, action: Action) -> Self {
        Button { label, action, enabled: true, icon: None, primary: false }
    }

    pub(super) fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub(super) fn icon(mut self, icon: ButtonIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(super) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}
