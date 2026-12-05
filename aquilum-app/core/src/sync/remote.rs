use crate::text::content::Content;
use std::fmt;
use std::io::{self, Write};

#[derive(Clone)]
pub struct RemoteFile {
    pub path: String,
    pub id: String,
    pub rev: String,
    pub checksum: String,
    pub size: u64,
    pub modified: u64,
}

pub struct Delta {
    pub changed: Vec<RemoteFile>,
    pub removed: Vec<String>,
    pub cursor: String,
}

#[derive(Debug)]
pub enum RemoteError {
    Auth,
    Stale,
    Missing,
    Taken,
    Offline(String),
    Failed(String),
}

impl RemoteError {
    pub fn transport(transport: ureq::Transport) -> Self {
        match transport.kind() {
            ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed | ureq::ErrorKind::Io => Self::Offline(transport.to_string()),
            _ => Self::Failed(transport.to_string()),
        }
    }
}

impl fmt::Display for RemoteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auth => formatter.write_str("облако отклонило вход, нужно подключиться заново"),
            Self::Stale => formatter.write_str("файл в облаке изменился во время синхронизации"),
            Self::Missing => formatter.write_str("файла или версии в облаке уже нет"),
            Self::Taken => formatter.write_str("в этом облаке база уже синхронизируется, резервной копией его взять нельзя"),
            Self::Offline(message) | Self::Failed(message) => formatter.write_str(message),
        }
    }
}

impl From<io::Error> for RemoteError {
    fn from(error: io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

pub type RemoteResult<T> = Result<T, RemoteError>;

pub trait Remote: Sync {
    fn cursor(&self) -> RemoteResult<String>;
    fn list(&self) -> RemoteResult<Vec<RemoteFile>>;
    fn delta(&self, cursor: &str) -> RemoteResult<Option<Delta>>;
    fn changed(&self, cursor: &str) -> RemoteResult<bool>;
    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()>;
    fn upload(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile>;
    fn delete(&self, file: &RemoteFile) -> RemoteResult<()>;
    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>>;
    fn checksum(&self, content: &dyn Content) -> io::Result<String>;
}
