use super::records::Memory;
use super::{Deletions, Outcome, Progress, RemoteError, Space, SyncError};
use crate::files::error::FileCommandError;
use crate::history::store::millis;
use crate::settings::models::SyncSettings;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime};

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    Login,
    Taken,
    Changed,
    Gone,
    Refused(String),
    Device(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum SyncStatus {
    Off(Option<Problem>),
    Login,
    Ready,
    Running(Progress),
    Deletions { planned: usize, here: usize, synced: usize },
    Offline,
    Paused,
    Unsynced { files: usize, first: String, problem: Problem },
    Full(Space),
    Failed(Problem),
}

impl Problem {
    pub fn of(error: &SyncError) -> Self {
        let line = |text: String| text.lines().next().unwrap_or_default().to_owned();
        match error {
            SyncError::Remote(RemoteError::Auth) => Self::Login,
            SyncError::Remote(RemoteError::Taken) => Self::Taken,
            SyncError::Remote(RemoteError::Stale) | SyncError::Changed | SyncError::File(FileCommandError::Conflict { .. }) => Self::Changed,
            SyncError::Remote(RemoteError::Missing) => Self::Gone,
            SyncError::Remote(remote) => Self::Refused(line(remote.to_string())),
            other => Self::Device(line(other.to_string())),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Login => "облако не принимает вход",
            Self::Taken => "облако уже основное на других устройствах",
            Self::Changed => "файл менялся во время синхронизации",
            Self::Gone => "файла уже нет в облаке",
            Self::Refused(text) | Self::Device(text) => text,
        })
    }
}

impl SyncStatus {
    pub fn connected(&self) -> bool {
        !matches!(self, Self::Off(_) | Self::Login)
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Deletions { planned, synced, .. } => format!("ждёт разрешения удалить {planned} из {synced} файлов"),
            Self::Offline => "нет сети".to_owned(),
            Self::Unsynced { files, first, problem } => format!("не синхронизировано файлов: {files}, первый — {first}: {problem}"),
            Self::Full(space) => format!("в облаке нет места, не отправлено файлов: {}", space.files),
            Self::Failed(problem) => problem.to_string(),
            other => format!("{other:?}"),
        }
    }
}

#[derive(Default)]
pub struct State {
    pub vault: Option<(PathBuf, SyncSettings, i64)>,
    pub memory: Memory,
    pub running: Option<Progress>,
    pub problem: Option<SyncStatus>,
    pub deletions: Deletions,
    pub due: Option<Instant>,
    pub asked: Option<Instant>,
    pub epoch: u64,
    pub passes: u64,
    pub failures: u32,
    pub closed: bool,
    pub login: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
}

impl State {
    pub fn status(&self, connected: bool) -> SyncStatus {
        if self.login.is_some() {
            SyncStatus::Login
        } else if !connected {
            SyncStatus::Off(match &self.problem {
                Some(SyncStatus::Failed(problem)) => Some(problem.clone()),
                _ => None,
            })
        } else if let Some(progress) = self.running {
            SyncStatus::Running(progress)
        } else {
            self.problem.clone().unwrap_or(SyncStatus::Ready)
        }
    }

    pub fn restart(&mut self) {
        self.epoch += 1;
        (self.memory, self.running, self.problem, self.failures, self.deletions) = (Memory::default(), None, None, 0, Deletions::Guard);
        self.due = Some(Instant::now());
    }

    pub fn settle(&mut self, passed: Result<Outcome, SyncError>) {
        self.running = None;
        self.passes = self.passes.wrapping_add(1);
        self.problem = match passed {
            Ok(outcome) if outcome.stopped => return,
            Ok(Outcome { full: Some(space), .. }) => Some(SyncStatus::Full(space)),
            Ok(outcome) if outcome.failed.is_empty() => {
                self.memory.done = Some(millis(SystemTime::now()));
                None
            }
            Ok(outcome) => match outcome.failed.iter().find(|(_, error)| !offline(error)) {
                Some((path, error)) => Some(SyncStatus::Unsynced { files: outcome.failed.len(), first: path.clone(), problem: Problem::of(error) }),
                None => Some(SyncStatus::Offline),
            },
            Err(SyncError::Deletions { planned, here, synced }) => Some(SyncStatus::Deletions { planned, here, synced }),
            Err(error) if offline(&error) => Some(SyncStatus::Offline),
            Err(error) => Some(SyncStatus::Failed(Problem::of(&error))),
        };
    }
}

fn offline(error: &SyncError) -> bool {
    matches!(error, SyncError::Remote(RemoteError::Offline(_)))
}
