use super::dropbox::hash::hex;
use super::http::{copy, json, Body, Dialect, Http, FIRST_PAUSE};
use super::polled::{Entry, Store};
use super::{Account, Client, Phone, RemoteError, RemoteFile, RemoteResult};
use crate::search::note_date::parse_at;
use crate::text::content::Content;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use std::io::{self, Write};
use std::thread;
use std::time::Duration;
use ureq::{Agent, Response};
use types::{Failure, Folder, Item, Link, Listing, Quota};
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
const DENIED: &str = "Яндекс Диск 403:";

pub struct Yandex {
    http: Http,
    api: &'static str,
    root: String,
    pause: Duration,
}

impl Yandex {
    pub fn new(account: Account, agent: Agent, folder: &str) -> Self {
        Self::at(API, account, agent, folder, FIRST_PAUSE)
    }

    pub fn at(api: &'static str, account: Account, agent: Agent, folder: &str, pause: Duration) -> Self {
        let http = Http::new(account, agent, Dialect { scheme: "OAuth", refused }, pause);
        Self { http, api, root: format!("app:/{folder}"), pause }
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

    fn settled(&self, path: &str, checksum: &str) -> RemoteResult<RemoteFile> {
        for attempt in 1..=SETTLE_TRIES {
            match self.meta(path) {
                Ok(file) if file.matches(checksum) => return Ok(file),
                Ok(_) | Err(RemoteError::Missing) => thread::sleep(self.pause * attempt.min(3)),
                Err(error) => return Err(error),
            }
        }
        Err(RemoteError::Failed(format!("Яндекс Диск не показал загруженный {path}")))
    }
}

impl Store for Yandex {
    fn children(&self, folder: &str) -> RemoteResult<Vec<Entry>> {
        let (path, limit) = (self.path(folder), PAGE.to_string());
        let mut found = Vec::new();
        loop {
            let from = found.len().to_string();
            let page = self.get::<Listing>("/resources", &[("path", &path), ("limit", &limit), ("offset", &from), ("fields", ITEMS)])?.embedded;
            let count = page.items.len();
            found.extend(page.items.into_iter().map(|item| (item.name.clone(), (item.kind != "dir").then(|| file(String::new(), item)))));
            if count == 0 || found.len() >= page.total {
                return Ok(found);
            }
        }
    }

    fn meta(&self, relative: &str) -> RemoteResult<RemoteFile> {
        Ok(file(relative.to_owned(), self.get("/resources", &[("path", &self.path(relative)), ("fields", ITEM)])?))
    }

    fn make_folder(&self, relative: &str) -> RemoteResult<()> {
        match self.act("PUT", "/resources", &[("path", &self.path(relative))]) {
            Ok(()) | Err(RemoteError::Stale) => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn put(&self, path: &str, content: &dyn Content, _: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        let checksum = self.checksum(content)?;
        let link: Link = self.get("/resources/upload", &[("path", &self.path(path)), ("overwrite", if replaces.is_some() { "true" } else { "false" })])?;
        self.http.send("PUT", &link.href, &[], Body::Bytes(content, 0..content.byte_len()), Ok)?;
        self.settled(path, &checksum)
    }

    fn remove(&self, file: &RemoteFile) -> RemoteResult<()> {
        self.act("DELETE", "/resources", &[("path", &self.path(&file.path)), ("permanently", "false")])
    }

    fn fetch(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        let link: Link = self.get("/resources/download", &[("path", &self.path(&file.path))])?;
        let response = self.http.send("GET", &link.href, &[], Body::Empty, Ok)?;
        copy(&mut response.into_reader(), out)
    }

    fn free(&self) -> RemoteResult<Option<u64>> {
        match self.get::<Quota>("", &[("fields", "total_space,used_space")]) {
            Ok(quota) => Ok(Some(quota.total_space.saturating_sub(quota.used_space))),
            Err(RemoteError::Failed(text)) if text.starts_with(DENIED) => Ok(None),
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

pub fn owner(account: Account, agent: Agent) -> RemoteResult<String> {
    app_folder(&Yandex::new(account, agent, ""))
}

fn app_folder(disk: &Yandex) -> RemoteResult<String> {
    Ok(disk.get::<Folder>("/resources", &[("path", &disk.path("")), ("fields", "resource_id")])?.resource_id)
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
        507 => RemoteError::Full,
        _ => RemoteError::Failed(format!("Яндекс Диск {status}: {} {}", failure.error, failure.description)),
    }
}

#[cfg(test)]
mod tests;
mod types;
