use super::dropbox::hash::hex;
use super::http::{copy, json, Body, Dialect, Http, FIRST_PAUSE};
use super::{Account, Client, Delta, Phone, Remote, RemoteError, RemoteFile, RemoteResult};
use crate::search::note_date::parse_at;
use crate::text::content::Content;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{self, Write};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use ureq::{Agent, Response};
use url::form_urlencoded;

pub const CLIENT: Client = Client {
    authorize: "https://oauth.yandex.ru/authorize",
    phone: Phone::Redirect("yx416287a44dc84924a5b319ef960a116e:///auth/finish?platform=android"),
    token: "https://oauth.yandex.ru/token",
    id: "416287a44dc84924a5b319ef960a116e",
    secret: "",
    params: &[("force_confirm", "yes")],
};

const API: &str = "https://cloud-api.yandex.net/v1/disk";
const PAGE: usize = 1000;
const ITEM: &str = "name,type,resource_id,revision,sha256,size,modified";
const ITEMS: &str = "_embedded.items.name,_embedded.items.type,_embedded.items.resource_id,_embedded.items.revision,_embedded.items.sha256,_embedded.items.size,_embedded.items.modified,_embedded.total";
const SETTLE_TRIES: u32 = 10;
const LISTS: usize = 8;
const CHECK: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
struct Item {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    resource_id: String,
    #[serde(default)]
    revision: u64,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    modified: String,
}

#[derive(Deserialize)]
struct Listing {
    #[serde(rename = "_embedded")]
    embedded: Page,
}

#[derive(Deserialize)]
struct Page {
    items: Vec<Item>,
    total: usize,
}

#[derive(Deserialize)]
struct Link {
    href: String,
}

#[derive(Deserialize)]
struct Folder {
    resource_id: String,
}

#[derive(Deserialize, Default)]
struct Failure {
    #[serde(default)]
    error: String,
    #[serde(default)]
    description: String,
}

pub struct Yandex {
    http: Http,
    api: &'static str,
    root: String,
    pause: Duration,
    check: Duration,
    folders: Mutex<HashSet<String>>,
}

impl Yandex {
    pub fn new(account: Account, agent: Agent, folder: &str) -> Self {
        Self::at(API, account, agent, folder, FIRST_PAUSE, CHECK)
    }

    pub fn at(api: &'static str, account: Account, agent: Agent, folder: &str, pause: Duration, check: Duration) -> Self {
        let http = Http::new(account, agent, Dialect { scheme: "OAuth", refused }, pause);
        Self { http, api, root: format!("app:/{folder}"), pause, check, folders: Mutex::default() }
    }

    fn url(&self, route: &str, params: &[(&str, &str)]) -> String {
        format!("{}{route}?{}", self.api, form_urlencoded::Serializer::new(String::new()).extend_pairs(params).finish())
    }

    fn path(&self, relative: &str) -> String {
        if relative.is_empty() { self.root.clone() } else { format!("{}/{relative}", self.root.trim_end_matches('/')) }
    }

    fn get<T: DeserializeOwned>(&self, route: &str, params: &[(&str, &str)]) -> RemoteResult<T> {
        self.http.send("GET", &self.url(route, params), &[], Body::Empty, json)
    }

    fn act(&self, method: &str, route: &str, params: &[(&str, &str)]) -> RemoteResult<()> {
        self.http.send(method, &self.url(route, params), &[], Body::Empty, Ok).map(drop)
    }

    fn children(&self, folder: &str, mut visit: impl FnMut(Item)) -> RemoteResult<()> {
        let (path, limit) = (self.path(folder), PAGE.to_string());
        let mut offset = 0;
        loop {
            let from = offset.to_string();
            let page = self.get::<Listing>("/resources", &[("path", &path), ("limit", &limit), ("offset", &from), ("fields", ITEMS)])?.embedded;
            let count = page.items.len();
            page.items.into_iter().for_each(&mut visit);
            offset += count;
            if count == 0 || offset >= page.total {
                return Ok(());
            }
        }
    }

    fn meta(&self, relative: &str) -> RemoteResult<RemoteFile> {
        Ok(file(relative.to_owned(), self.get("/resources", &[("path", &self.path(relative)), ("fields", ITEM)])?))
    }

    fn list(&self) -> RemoteResult<Vec<RemoteFile>> {
        let (mut files, mut level) = (Vec::new(), vec![String::new()]);
        while !level.is_empty() {
            let listed = thread::scope(|scope| {
                let walk = |part: &[String]| -> RemoteResult<Vec<(String, Item)>> {
                    let mut found = Vec::new();
                    for folder in part {
                        self.children(folder, |item| found.push((if folder.is_empty() { item.name.clone() } else { format!("{folder}/{}", item.name) }, item)))?;
                    }
                    Ok(found)
                };
                let parts: Vec<_> = level.chunks(level.len().div_ceil(LISTS)).map(|part| scope.spawn(move || walk(part))).collect();
                parts.into_iter().map(|part| part.join().expect("обход папок Яндекс Диска")).collect::<RemoteResult<Vec<_>>>()
            })?;
            self.folders.lock().expect("папки Яндекс Диска").extend(level.drain(..));
            for (path, item) in listed.into_iter().flatten() {
                if item.kind == "dir" {
                    level.push(path);
                } else {
                    files.push(file(path, item));
                }
            }
        }
        Ok(files)
    }

    fn current(&self, file: &RemoteFile) -> RemoteResult<()> {
        match self.meta(&file.path) {
            Ok(now) if now.rev == file.rev => Ok(()),
            Ok(_) | Err(RemoteError::Missing) => Err(RemoteError::Stale),
            Err(error) => Err(error),
        }
    }

    fn make_folder(&self, relative: &str) -> RemoteResult<()> {
        match self.act("PUT", "/resources", &[("path", &self.path(relative))]) {
            Ok(()) | Err(RemoteError::Stale) => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn parents(&self, path: &str) -> RemoteResult<()> {
        let mut known = self.folders.lock().expect("папки Яндекс Диска");
        for folder in path.match_indices('/').map(|(end, _)| &path[..end]) {
            if known.insert(folder.to_owned()) {
                self.make_folder(folder).inspect_err(|_| {
                    known.remove(folder);
                })?;
            }
        }
        Ok(())
    }

    fn settled(&self, path: &str, checksum: &str) -> RemoteResult<RemoteFile> {
        for attempt in 1..=SETTLE_TRIES {
            match self.meta(path) {
                Ok(file) if file.checksum == checksum => return Ok(file),
                Ok(_) | Err(RemoteError::Missing) => thread::sleep(self.pause * attempt.min(3)),
                Err(error) => return Err(error),
            }
        }
        Err(RemoteError::Failed(format!("Яндекс Диск не показал загруженный {path}")))
    }
}

impl Remote for Yandex {
    fn snapshot(&self) -> RemoteResult<(String, Vec<RemoteFile>)> {
        match self.get::<serde_json::Value>("/resources", &[("path", &self.root), ("fields", "type")]) {
            Err(RemoteError::Missing) => self.make_folder("")?,
            found => drop(found?),
        }
        let files = self.list()?;
        Ok((fingerprint(&files), files))
    }

    fn delta(&self, _: &str) -> RemoteResult<Option<Delta>> {
        Ok(None)
    }

    fn changed(&self, cursor: &str) -> RemoteResult<bool> {
        thread::sleep(self.check);
        Ok(fingerprint(&self.list()?) != cursor)
    }

    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        let link: Link = self.get("/resources/download", &[("path", &self.path(&file.path))])?;
        let response = self.http.send("GET", &link.href, &[], Body::Empty, Ok)?;
        copy(&mut response.into_reader(), out)
    }

    fn upload(&self, path: &str, content: &dyn Content, _: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        let checksum = self.checksum(content)?;
        if let Some(file) = replaces {
            self.current(file)?;
        }
        self.parents(path)?;
        let overwrite = if replaces.is_some() { "true" } else { "false" };
        let link: Link = self.get("/resources/upload", &[("path", &self.path(path)), ("overwrite", overwrite)])?;
        self.http.send("PUT", &link.href, &[], Body::Bytes(content, 0..content.byte_len()), Ok)?;
        self.settled(path, &checksum)
    }

    fn delete(&self, file: &RemoteFile) -> RemoteResult<()> {
        match self.meta(&file.path) {
            Err(RemoteError::Missing) => return Ok(()),
            Ok(now) if now.rev != file.rev => return Err(RemoteError::Stale),
            found => drop(found?),
        }
        match self.act("DELETE", "/resources", &[("path", &self.path(&file.path)), ("permanently", "false")]) {
            Err(RemoteError::Missing) => Ok(()),
            deleted => deleted,
        }
    }

    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>> {
        match self.meta(path) {
            Ok(file) => Ok(Some(file)),
            Err(RemoteError::Missing) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn checksum(&self, content: &dyn Content) -> io::Result<String> {
        let mut hash = Sha256::new();
        content.read(0..content.byte_len(), &mut |bytes| {
            hash.update(bytes);
            Ok(())
        })?;
        Ok(hex(&hash.finalize()))
    }
}

pub fn vaults(account: Account, agent: Agent) -> RemoteResult<Vec<String>> {
    folders(&Yandex::new(account, agent, ""))
}

pub fn owner(account: Account, agent: Agent) -> RemoteResult<String> {
    app_folder(&Yandex::new(account, agent, ""))
}

fn app_folder(disk: &Yandex) -> RemoteResult<String> {
    Ok(disk.get::<Folder>("/resources", &[("path", &disk.path("")), ("fields", "resource_id")])?.resource_id)
}

fn folders(disk: &Yandex) -> RemoteResult<Vec<String>> {
    let mut names = Vec::new();
    let listed = disk.children("", |item| {
        if item.kind == "dir" {
            names.push(item.name);
        }
    });
    match listed {
        Err(RemoteError::Missing) => {}
        listed => listed?,
    }
    Ok(names)
}

fn fingerprint(files: &[RemoteFile]) -> String {
    let mut sorted: Vec<&RemoteFile> = files.iter().collect();
    sorted.sort_unstable_by(|left, right| left.path.cmp(&right.path));
    let mut hasher = Sha256::new();
    for file in sorted {
        hasher.update(format!("{}\0{}\0{}\n", file.path, file.rev, file.checksum));
    }
    hex(&hasher.finalize())
}

fn file(path: String, item: Item) -> RemoteFile {
    let modified = item.modified.get(..19).and_then(|stamp| parse_at(stamp, 0)).map_or(0, |nanos| (nanos / 1_000_000) as u64);
    RemoteFile { path, id: item.resource_id, rev: item.revision.to_string(), checksum: item.sha256, size: item.size, modified }
}

fn refused(status: u16, response: Response) -> RemoteError {
    let failure: Failure = serde_json::from_reader(response.into_reader()).unwrap_or_default();
    match status {
        404 => RemoteError::Missing,
        409 | 412 => RemoteError::Stale,
        _ => RemoteError::Failed(format!("Яндекс Диск {status}: {} {}", failure.error, failure.description)),
    }
}

#[cfg(test)]
mod tests;
