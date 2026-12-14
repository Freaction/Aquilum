use crate::sync::{Remote, RemoteError, SyncError};
use std::mem::discriminant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Any,
    List,
    Space,
    Download,
    Upload,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Offline,
    Auth,
    Refused,
    Gone,
}

impl Fault {
    pub fn error(self) -> RemoteError {
        match self {
            Self::Offline => RemoteError::Offline("нет сети".into()),
            Self::Auth => RemoteError::Auth,
            Self::Refused => RemoteError::Failed("облако отказало".into()),
            Self::Gone => RemoteError::Missing,
        }
    }

    pub fn caused(self, error: &SyncError) -> bool {
        matches!(error, SyncError::Remote(remote) if discriminant(remote) == discriminant(&self.error()))
    }
}

pub trait Lab: Remote {
    fn put(&self, path: &str, text: &str);
    fn text(&self, path: &str) -> Option<String>;
    fn paths(&self) -> Vec<String>;
    fn fail(&self, op: Op, path: &str, fault: Fault);
    fn heal(&self);
    fn leave(&self, free: u64, reported: bool);
    fn attempts(&self) -> usize;
}
