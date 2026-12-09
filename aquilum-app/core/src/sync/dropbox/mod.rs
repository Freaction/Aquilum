mod api;
pub(super) mod hash;
mod types;

use self::api::{copy, json, Api, Body, CONTENT};
use self::hash::content_hash;
use self::types::{Cursor, Entry, Metadata, Notice, Owner, Session};
use super::scan::key;
use super::{Account, Client, Delta, Phone, Remote, RemoteError, RemoteFile, RemoteResult};
use crate::search::note_date::{parse_at, to_civil_at};
use crate::text::content::Content;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::thread;
use std::time::Duration;
use ureq::Agent;

pub const CLIENT: Client = Client {
    authorize: "https://www.dropbox.com/oauth2/authorize",
    phone: Phone::Connect("https://www.dropbox.com/1/connect"),
    token: "https://api.dropboxapi.com/oauth2/token",
    id: "ytvmy13es5psczr",
    secret: "",
    params: &[("token_access_type", "offline")],
};

const SINGLE_UPLOAD: usize = 150 * 1024 * 1024;
const UPLOAD_PART: usize = 64 * 1024 * 1024;
const NOTIFY: &str = "https://notify.dropboxapi.com/2/files/list_folder/longpoll";
const LISTEN: u64 = 120;
const JITTER: u64 = 90;

pub struct Dropbox {
    api: Api,
    root: String,
}

impl Dropbox {
    pub fn new(account: Account, agent: Agent, folder: &str) -> Self {
        Self { api: Api::new(account, agent), root: if folder.is_empty() { String::new() } else { format!("/{folder}") } }
    }

    #[cfg(test)]
    pub fn remove(&self) -> RemoteResult<()> {
        self.api.rpc::<serde_json::Value>("files/delete_v2", &json!({ "path": self.root })).map(drop)
    }

    fn file(&self, metadata: Metadata) -> Option<RemoteFile> {
        Some(RemoteFile {
            path: self.relative(&metadata.path_display)?,
            id: metadata.id,
            rev: metadata.rev,
            checksum: metadata.content_hash,
            size: metadata.size,
            modified: parse_at(metadata.client_modified.trim_end_matches('Z'), 0).map_or(0, |nanos| (nanos / 1_000_000) as u64),
        })
    }

    fn relative(&self, display: &str) -> Option<String> {
        let skip = self.root.chars().count() + 1;
        let prefix: String = display.chars().take(skip).collect();
        if key(&prefix) != key(&format!("{}/", self.root)) {
            return None;
        }
        let relative: String = display.chars().skip(skip).collect();
        (!relative.is_empty()).then_some(relative)
    }

    fn cursor(&self) -> RemoteResult<String> {
        let latest = |api: &Api| api.rpc::<Cursor>("files/list_folder/get_latest_cursor", &json!({ "path": self.root, "recursive": true }));
        let cursor = match latest(&self.api) {
            Err(RemoteError::Missing) => {
                match self.api.rpc::<Value>("files/create_folder_v2", &json!({ "path": self.root })) {
                    Ok(_) | Err(RemoteError::Stale) => latest(&self.api)?,
                    Err(error) => return Err(error),
                }
            }
            cursor => cursor?,
        };
        Ok(cursor.cursor)
    }

    fn list(&self) -> RemoteResult<Vec<RemoteFile>> {
        let mut files = Vec::new();
        let first = self.api.rpc("files/list_folder", &json!({ "path": self.root, "recursive": true }))?;
        self.api.pages(first, |entry| {
            if let Entry::File(metadata) = entry {
                files.extend(self.file(metadata));
            }
            Ok(())
        })?;
        Ok(files)
    }

    fn upload_parts(&self, content: &dyn Content, commit: Value) -> RemoteResult<Metadata> {
        let url = |route: &str| format!("{CONTENT}files/upload_session/{route}");
        let length = content.byte_len();
        let part = |start: usize| Body::Bytes(content, start..(start + UPLOAD_PART).min(length));
        let session: Session = json(self.api.call(&url("start"), Some(&json!({ "close": false })), part(0))?)?;
        let mut offset = UPLOAD_PART;
        while offset + UPLOAD_PART < length {
            let cursor = json!({ "cursor": { "session_id": session.session_id, "offset": offset }, "close": false });
            self.api.call(&url("append_v2"), Some(&cursor), part(offset))?;
            offset += UPLOAD_PART;
        }
        let finish = json!({ "cursor": { "session_id": session.session_id, "offset": offset }, "commit": commit });
        json(self.api.call(&url("finish"), Some(&finish), part(offset))?)
    }
}

impl Remote for Dropbox {
    fn snapshot(&self) -> RemoteResult<(String, Vec<RemoteFile>)> {
        let cursor = self.cursor()?;
        Ok((cursor, self.list()?))
    }

    fn changed(&self, cursor: &str) -> RemoteResult<bool> {
        wait_for_changes(NOTIFY, cursor)
    }

    fn delta(&self, cursor: &str) -> RemoteResult<Option<Delta>> {
        let first = match self.api.rpc("files/list_folder/continue", &json!({ "cursor": cursor })) {
            Err(RemoteError::Missing) => return Ok(None),
            page => page?,
        };
        let root = key(&self.root);
        let (mut changed, mut removed) = (BTreeMap::new(), Vec::new());
        let cursor = self.api.pages(first, |entry| {
            match entry {
                Entry::File(metadata) => {
                    if let Some(file) = self.file(metadata) {
                        changed.insert(file.path.clone(), file);
                    }
                }
                Entry::Deleted { path_lower, .. } if path_lower == root => {
                    return Err(RemoteError::Failed(format!("папка {} пропала из Dropbox — проход остановлен", self.root)));
                }
                Entry::Deleted { path_display, .. } => {
                    if let Some(path) = self.relative(&path_display) {
                        let want = key(&path);
                        let folder = format!("{want}/");
                        changed.retain(|known, _| key(known) != want && !key(known).starts_with(&folder));
                        removed.push(path);
                    }
                }
                Entry::Folder { .. } => {}
            }
            Ok(())
        })?;
        Ok(Some(Delta { changed: changed.into_values().collect(), removed, cursor }))
    }

    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        let arg = json!({ "path": format!("rev:{}", file.rev) });
        let response = self.api.call(&format!("{CONTENT}files/download"), Some(&arg), Body::Empty)?;
        copy(&mut response.into_reader(), out)
    }

    fn upload(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        let mode = match replaces {
            Some(file) => json!({ ".tag": "update", "update": file.rev }),
            None => json!("add"),
        };
        let commit = json!({ "path": format!("{}/{path}", self.root), "mode": mode, "autorename": false, "strict_conflict": true, "mute": true, "client_modified": timestamp(modified) });
        let metadata = match content.byte_len() {
            length if length <= SINGLE_UPLOAD => json(self.api.call(&format!("{CONTENT}files/upload"), Some(&commit), Body::Bytes(content, 0..length))?)?,
            _ => self.upload_parts(content, commit)?,
        };
        self.file(metadata).ok_or_else(|| RemoteError::Failed(format!("Dropbox записал {path} вне папки синхронизации")))
    }

    fn delete(&self, file: &RemoteFile) -> RemoteResult<()> {
        match self.api.rpc::<Value>("files/delete_v2", &json!({ "path": format!("{}/{}", self.root, file.path), "parent_rev": file.rev })) {
            Err(RemoteError::Missing) => Ok(()),
            deleted => deleted.map(drop),
        }
    }

    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>> {
        match self.api.rpc::<Metadata>("files/get_metadata", &json!({ "path": format!("{}/{path}", self.root) })) {
            Ok(metadata) => Ok(self.file(metadata)),
            Err(RemoteError::Missing) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn checksum(&self, content: &dyn Content) -> io::Result<String> {
        content_hash(content)
    }
}

pub fn vaults(account: Account, agent: Agent) -> RemoteResult<Vec<String>> {
    folders(&Api::new(account, agent))
}

fn wait_for_changes(notify: &str, cursor: &str) -> RemoteResult<bool> {
    let agent = crate::web_agent::agent("sync", Duration::from_secs(LISTEN + JITTER + 30));
    let request = agent.post(notify).set("Content-Type", "application/json");
    let notice: Notice = match request.send_string(&json!({ "cursor": cursor, "timeout": LISTEN }).to_string()) {
        Ok(response) => json(response)?,
        Err(ureq::Error::Status(400, _)) => return Ok(true),
        Err(ureq::Error::Status(status, _)) => return Err(RemoteError::Failed(format!("Dropbox ответил {status} на ожидание изменений"))),
        Err(ureq::Error::Transport(transport)) => return Err(RemoteError::transport(transport)),
    };
    thread::sleep(Duration::from_secs(notice.backoff.unwrap_or(0)));
    Ok(notice.changes)
}

pub fn owner(account: Account, agent: Agent) -> RemoteResult<String> {
    account_id(&Api::new(account, agent))
}

fn account_id(api: &Api) -> RemoteResult<String> {
    Ok(api.rpc::<Owner>("users/get_current_account", &Value::Null)?.account_id)
}

fn folders(api: &Api) -> RemoteResult<Vec<String>> {
    let mut names = Vec::new();
    let first = api.rpc("files/list_folder", &json!({ "path": "", "recursive": false }))?;
    api.pages(first, |entry| {
        match entry {
            Entry::Folder { name } => names.push(name),
            _ => {}
        }
        Ok(())
    })?;
    Ok(names)
}

fn timestamp(modified: u64) -> String {
    let (year, month, day, seconds) = to_civil_at(modified as i64 * 1_000_000, 0);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", seconds / 3600, seconds % 3600 / 60, seconds % 60)
}

#[cfg(test)]
mod tests;
