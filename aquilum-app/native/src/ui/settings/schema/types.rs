use std::path::PathBuf;
use std::time::Instant;

use aquilum_core::mcp::McpStatus;
use aquilum_core::settings::models::{AppConfig, SyncSettings};
use aquilum_core::sync::{Cloud, Deletions, Large, Size, SyncStatus};
use super::Number;
use crate::ui::icons::logos::Logo;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Index(usize),
    Number(f64),
    Text(String),
}

#[derive(Clone, Copy)]
pub enum Setter {
    Config(fn(&mut AppConfig, &Value)),
    VaultSync(fn(&mut SyncSettings, &Value)),
    Scale,
    HomePage,
    Autostart,
    Microphone,
    Playback,
    SignIn(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SignIn {
    pub cloud: Cloud,
    pub backup: bool,
    pub fields: [String; 3],
}

#[derive(Clone)]
pub struct CloudState {
    pub cloud: Cloud,
    pub status: SyncStatus,
    pub due: Option<std::time::Instant>,
    pub last: Option<u64>,
    pub backup: bool,
}

pub struct Context {
    pub workspace: Option<PathBuf>,
    pub scale: f64,
    pub compact: bool,
    pub home_page: String,
    pub mcp: Option<McpStatus>,
    pub copied: Option<usize>,
    pub trash_page: usize,
    pub autostart: Option<bool>,
    pub update: Option<crate::updater::Status>,
    pub clouds: Vec<CloudState>,
    pub sign_in: Option<SignIn>,
    pub vault_sync: Option<SyncSettings>,
    pub sync_large: Vec<Large>,
    pub sync_size: Size,
    pub dictation: Option<super::DictationState>,
}

impl Context {
    #[cfg(test)]
    pub fn new(scale: f64) -> Self {
        Context { workspace: None, scale, compact: false, home_page: String::new(), mcp: None, copied: None, trash_page: 0, autostart: None, update: None, clouds: Cloud::ALL.iter().map(|&cloud| CloudState { cloud, status: SyncStatus::Off(None), due: None, last: None, backup: false }).collect(), sign_in: None, vault_sync: None, sync_large: Vec::new(), sync_size: Size::default(), dictation: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    OpenTrash,
    Wipe(Wipe),
    SyncConnect(Cloud, bool),
    SyncSignIn,
    SyncDisconnect(Cloud),
    SyncDeletions(Cloud, Deletions),
    SyncMakeMain(Cloud),
    SyncPause(Cloud, bool),
    Menu(Vec<Button>),
    Reveal(String),
    SyncSend(Vec<String>),
    Trash(String),
    Restore(String),
    TrashPage(usize),
    CreateTemplates,
    NewToken,
    Copy(usize, String),
    OpenUrl(String),
    AppSettings(String),
    CheckUpdates,
    InstallUpdate,
    DictationDownload,
    DictationCancel,
    DictationRemove,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wipe {
    History,
    Trash,
}

impl Wipe {
    pub fn key(self, name: &str) -> String {
        let section = if self == Wipe::History { "history" } else { "trash" };
        format!("settings.{section}.{name}")
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Muted,
    Secondary,
    Danger,
    Success,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Switch(bool),
    Locked(bool),
    Segmented { options: Vec<String>, selected: usize },
    Dropdown { options: Vec<String>, selected: usize },
    Number(Number),
    Text { value: String, commit: bool, secret: bool },
    Color(String),
    Kbd(String),
    Buttons(Vec<Button>),
    Syncing(Vec<Button>),
    Status { text: String, tone: Tone },
}

pub struct Row {
    pub label: String,
    pub description: Option<String>,
    pub control: Control,
    pub setter: Option<Setter>,
    pub code: Option<String>,
    pub countdown: Option<(Instant, fn(u64) -> String)>,
    pub logo: Option<&'static Logo>,
    pub tag: Option<(String, Tone)>,
    pub nested: Vec<Row>,
    pub alert: bool,
    pub press: Option<Action>,
}

pub struct Block {
    pub title: String,
    pub rows: Vec<Row>,
}
