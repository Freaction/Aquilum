use super::http::{copy, Body, Dialect, Http, FIRST_PAUSE};
use super::polled::{Entry, Store};
use super::{account, Account, RemoteError, RemoteFile, RemoteResult};
use crate::text::content::Content;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;
use ureq::{Agent, Response};
use url::Url;

mod listing;
#[cfg(test)]
mod server;
#[cfg(test)]
pub(crate) mod tests;

pub const MAIL: &str = "https://webdav.cloud.mail.ru/Aquilum";
pub const NEXTCLOUD: &str = "{address}/remote.php/dav/files/{user}/Aquilum";
pub const ANY: &str = "{address}";
const DENIED: &str = "WebDAV 403";
const QUOTA: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:quota-available-bytes/></d:prop></d:propfind>"#;

#[derive(Serialize, Deserialize)]
pub struct Credentials {
    address: String,
    user: String,
    password: String,
}

pub struct Webdav {
    http: Http,
    root: Url,
}

impl Credentials {
    pub fn new(template: &str, address: &str, user: &str, password: &str) -> RemoteResult<Self> {
        let (address, user) = (address.trim().trim_end_matches('/'), user.trim());
        let fixed = template.split_once("{address}").map_or("", |(_, rest)| rest.split('{').next().unwrap_or_default());
        let server = if fixed.is_empty() { address } else { address.split(fixed).next().unwrap_or(address) };
        let location = template.replace("{address}", server).replace("{user}", &utf8_percent_encode(user, NON_ALPHANUMERIC).to_string());
        let full = if location.contains("://") { location } else { format!("https://{location}") };
        let parsed = Url::parse(&full).ok().filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host());
        let parsed = parsed.filter(|_| !(server.is_empty() && template.contains("{address}")));
        let address = parsed.ok_or_else(|| RemoteError::Failed(format!("адрес сервера не разобран: {address}")))?;
        Ok(Self { address: address.into(), user: user.to_owned(), password: password.trim().to_owned() })
    }

    pub fn open(file: &Path) -> RemoteResult<Self> {
        account::load(file)?.ok_or(RemoteError::Auth)
    }

    pub fn owner(&self) -> String {
        format!("{}\n{}", self.address, self.user)
    }

    pub fn checked(self, agent: Agent) -> RemoteResult<Self> {
        self.store(agent, "")?.make_folder("").map(|()| self)
    }

    pub fn store(&self, agent: Agent, folder: &str) -> RemoteResult<Webdav> {
        self.store_at(agent, folder, FIRST_PAUSE)
    }

    pub fn store_at(&self, agent: Agent, folder: &str, pause: Duration) -> RemoteResult<Webdav> {
        let address = Url::parse(&self.address).map_err(|error| RemoteError::Failed(error.to_string()))?;
        let access = STANDARD.encode(format!("{}:{}", self.user, self.password));
        let http = Http::new(Account::fixed(agent.clone(), access), agent, Dialect { scheme: "Basic", refused }, pause);
        Ok(Webdav { root: join(&address, folder, true), http })
    }
}

impl Webdav {
    fn url(&self, relative: &str, folder: bool) -> Url {
        join(&self.root, relative, folder)
    }

    fn propfind(&self, url: &Url, depth: &str) -> RemoteResult<Vec<Entry>> {
        let listed = self.http.send("PROPFIND", url.as_str(), &[("Depth", depth)], Body::Empty, |response| listing::entries(url, response));
        listed.map_err(|error| match error {
            RemoteError::Failed(text) if text.starts_with(DENIED) => RemoteError::Auth,
            error => error,
        })
    }

    fn act(&self, method: &str, url: &Url, headers: &[(&str, &str)]) -> RemoteResult<()> {
        self.http.send(method, url.as_str(), headers, Body::Empty, Ok).map(drop)
    }

    fn make(&self, url: &Url) -> RemoteResult<()> {
        let Err(error) = self.act("MKCOL", url, &[]) else { return Ok(()) };
        match self.propfind(url, "0") {
            Err(RemoteError::Missing) => {}
            found => return found.map(drop),
        }
        self.make(&url.join("..").ok().filter(|above| above != url).ok_or(error)?)?;
        self.act("MKCOL", url, &[])
    }
}

impl Store for Webdav {
    fn children(&self, folder: &str) -> RemoteResult<Vec<Entry>> {
        let url = self.url(folder, true);
        let (mut inside, own) = (Vec::new(), listing::decoded(url.path()));
        for (path, file) in self.propfind(&url, "1")? {
            match format!("{}/", path.trim_end_matches('/')).strip_prefix(&own).map(|name| name.trim_end_matches('/')) {
                Some("") => {}
                Some(name) if !name.contains('/') => inside.push((name.to_owned(), file)),
                _ => return Err(RemoteError::Failed(format!("WebDAV ответил про чужую папку: {path}"))),
            }
        }
        Ok(inside)
    }

    fn meta(&self, path: &str) -> RemoteResult<RemoteFile> {
        let found = self.propfind(&self.url(path, false), "0")?.into_iter().next().and_then(|(_, file)| file);
        found.map(|file| RemoteFile { path: path.to_owned(), ..file }).ok_or(RemoteError::Missing)
    }

    fn make_folder(&self, path: &str) -> RemoteResult<()> {
        self.make(&self.url(path, true))
    }

    fn put(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        let condition = match replaces {
            Some(file) => unchanged(file),
            None => match self.meta(path) {
                Err(RemoteError::Missing) => Some(("If-None-Match", "*")),
                found => return found.and(Err(RemoteError::Stale)),
            },
        };
        let seconds = (modified / 1000).max(replaces.map_or(0, |file| file.modified / 1000 + 1));
        let stamp = seconds.to_string();
        let headers: Vec<(&str, &str)> = condition.into_iter().chain((seconds != 0).then_some(("X-OC-Mtime", stamp.as_str()))).collect();
        let confirmed = |response: Response| Ok(response.header("X-OC-MTime").and(response.header("ETag")).map(str::to_owned));
        let size = content.byte_len() as u64;
        let sent = match self.http.send("PUT", self.url(path, false).as_str(), &headers, Body::Bytes(content, 0..content.byte_len()), confirmed)? {
            Some(rev) => RemoteFile { path: path.to_owned(), id: String::new(), rev, checksum: String::new(), size, modified: seconds * 1000 },
            None => self.meta(path).and_then(|sent| if sent.size == size { Ok(sent) } else { Err(RemoteError::Failed(format!("WebDAV сохранил {path} не полностью"))) })?,
        };
        match replaces {
            Some(old) if old.rev == sent.rev => Err(RemoteError::Failed(format!("сервер не отметил новую версию {path}, она уйдёт следующим проходом"))),
            _ => Ok(sent),
        }
    }

    fn remove(&self, file: &RemoteFile) -> RemoteResult<()> {
        self.act("DELETE", &self.url(&file.path, false), unchanged(file).as_slice())
    }

    fn fetch(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        let response = self.http.send("GET", self.url(&file.path, false).as_str(), &[], Body::Empty, Ok)?;
        copy(&mut response.into_reader(), out)
    }

    fn free(&self) -> RemoteResult<Option<u64>> {
        self.http.send("PROPFIND", self.url("", true).as_str(), &[("Depth", "0")], Body::Xml(QUOTA), listing::free)
    }

    fn checksum(&self, _: &dyn Content) -> io::Result<String> {
        Ok(String::new())
    }
}

fn unchanged(file: &RemoteFile) -> Option<(&'static str, &str)> {
    Some(("If-Match", file.rev.as_str())).filter(|(_, rev)| rev.starts_with('"'))
}

fn join(base: &Url, relative: &str, folder: bool) -> Url {
    let mut url = base.clone();
    let mut segments = url.path_segments_mut().expect("адрес WebDAV начинается с http");
    segments.pop_if_empty().extend(relative.split('/').filter(|part| !part.is_empty()));
    if folder {
        segments.push("");
    }
    drop(segments);
    url
}

fn refused(status: u16, response: Response) -> RemoteError {
    match status {
        404 => RemoteError::Missing,
        409 | 412 => RemoteError::Stale,
        507 => RemoteError::Full,
        _ => {
            let reason = response.status_text().to_owned();
            let said = response.into_string().unwrap_or_default();
            let plain = said.lines().next().filter(|line| !line.trim().is_empty() && !line.contains('<'));
            RemoteError::Failed(format!("WebDAV {status}: {}", plain.unwrap_or(&reason)))
        }
    }
}
