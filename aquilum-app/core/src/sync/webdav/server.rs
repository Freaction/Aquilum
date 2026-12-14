use crate::http::{Connection, Head};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use percent_encoding::{percent_decode_str, AsciiSet, NON_ALPHANUMERIC};
use std::collections::BTreeMap;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

mod reply;

pub const USER: &str = "user@mail.ru";
pub const PASSWORD: &str = "пароль приложения";
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC.remove(b'/').remove(b'-').remove(b'.').remove(b'_');

#[derive(Clone, Copy)]
pub struct Manner {
    pub prefix: &'static str,
    pub absolute: bool,
    pub etags: bool,
    pub quoted: bool,
    pub slashes: bool,
    pub dates: bool,
    pub conditions: bool,
    pub denial: u16,
    pub shift: &'static str,
}

pub const SABRE: Manner = Manner { prefix: "d", absolute: false, etags: true, quoted: true, slashes: true, dates: true, conditions: true, denial: 401, shift: "" };
pub const MAIL: Manner = Manner { quoted: false, slashes: false, dates: false, conditions: false, denial: 403, ..SABRE };
pub const NGINX: Manner = Manner { prefix: "D", etags: false, conditions: false, ..SABRE };
pub const SHAREPOINT: Manner = Manner { prefix: "", absolute: true, ..SABRE };

type File = (Vec<u8>, u64, u64);

#[derive(Default)]
pub struct Disk {
    pub nodes: BTreeMap<String, Option<File>>,
    pub seen: Vec<(String, String)>,
    pub faults: Vec<(&'static str, &'static str, u16)>,
    pub broken: Vec<(&'static str, String, u16)>,
    pub capacity: Option<(u64, bool)>,
    confirmed: String,
    clock: u64,
}

pub struct Server {
    pub address: String,
    disk: Arc<Mutex<Disk>>,
}

impl Server {
    pub fn start(manner: Manner) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let disk = Arc::new(Mutex::new(Disk::default()));
        disk.lock().unwrap().nodes.insert(String::new(), None);
        let (shared, origin) = (Arc::clone(&disk), address.clone());
        thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                let (disk, origin) = (Arc::clone(&shared), origin.clone());
                thread::spawn(move || serve(&stream, &disk, manner, &origin));
            }
        });
        Self { address, disk }
    }

    pub fn disk(&self) -> MutexGuard<'_, Disk> {
        self.disk.lock().unwrap()
    }
}

impl Disk {
    pub fn store(&mut self, path: &str, bytes: &[u8], seconds: Option<u64>) -> bool {
        self.clock += 1;
        for (end, _) in path.match_indices('/') {
            self.nodes.entry(path[..end].to_owned()).or_insert(None);
        }
        self.nodes.insert(path.to_owned(), Some((bytes.to_vec(), seconds.unwrap_or(1_700_000_000 + self.clock), self.clock))).is_none()
    }

    pub fn remove(&mut self, path: &str) -> bool {
        let before = self.nodes.len();
        self.nodes.retain(|known, _| known != path && !known.starts_with(&format!("{path}/")));
        self.nodes.len() != before
    }

    pub fn files(&self) -> Vec<&str> {
        self.nodes.iter().filter(|(_, node)| node.is_some()).map(|(path, _)| path.as_str()).collect()
    }

    pub fn text(&self, path: &str) -> Option<String> {
        self.nodes.get(path)?.as_ref().map(|(bytes, ..)| String::from_utf8_lossy(bytes).into_owned())
    }

    pub fn count(&self, method: &str) -> usize {
        self.seen.iter().filter(|(seen, _)| seen == method).count()
    }

    pub fn used(&self) -> u64 {
        self.nodes.values().flatten().map(|(bytes, ..)| bytes.len() as u64).sum()
    }

    fn answer(&mut self, head: &Head, method: &str, path: &str, body: &[u8], manner: Manner, origin: &str) -> (u16, Vec<u8>) {
        if head.header("Authorization") != Some(&format!("Basic {}", STANDARD.encode(format!("{USER}:{PASSWORD}")))) {
            return (manner.denial, b"Wrong credentials".to_vec());
        }
        if let Some(index) = self.faults.iter().position(|(asked, end, _)| *asked == method && path.ends_with(end)) {
            return (self.faults.remove(index).2, Vec::new());
        }
        if let Some((.., status)) = self.broken.iter().find(|(asked, end, _)| (asked.is_empty() || *asked == method) && path.ends_with(end.as_str())) {
            return (*status, Vec::new());
        }
        let above = matches!(self.nodes.get(path.rsplit_once('/').map_or("", |(parent, _)| parent)), Some(None));
        let tag = self.nodes.get(path).and_then(Option::as_ref).map(|file| manner.tag(file));
        let unmet = head.header("If-Match").is_some_and(|asked| tag.as_deref() != Some(asked)) || head.header("If-None-Match").is_some() && tag.is_some();
        let replaced = self.nodes.get(path).and_then(Option::as_ref).map_or(0, |(bytes, ..)| bytes.len() as u64);
        match method {
            "QUOTA" | "PROPFIND" if !self.nodes.contains_key(path) => (404, Vec::new()),
            "QUOTA" if self.capacity.is_some_and(|(_, reported)| reported) => {
                let free = self.capacity.map_or(0, |(limit, _)| limit.saturating_sub(self.used()));
                (207, manner.quota(path, free).into_bytes())
            }
            "QUOTA" | "PROPFIND" => {
                let (deep, inside) = (head.header("Depth") == Some("1"), format!("{path}/"));
                let listed = self.nodes.iter().filter(|(known, _)| *known == path || deep && known.strip_prefix(&inside).is_some_and(|rest| !rest.contains('/')));
                let answers: String = listed.map(|(known, node)| manner.response(origin, known, node.as_ref())).collect();
                (207, manner.named(format!(r#"<?xml version="1.0" encoding="utf-8"?><d:multistatus xmlns:d="DAV:">{answers}</d:multistatus>"#)).into_bytes())
            }
            "MKCOL" if self.nodes.contains_key(path) => (405, Vec::new()),
            "MKCOL" | "PUT" if !above => (409, Vec::new()),
            "MKCOL" => {
                self.nodes.insert(path.to_owned(), None);
                (201, Vec::new())
            }
            "PUT" | "DELETE" if manner.conditions && unmet => (412, Vec::new()),
            "PUT" if matches!(self.nodes.get(path), Some(None)) => (405, Vec::new()),
            "PUT" if self.capacity.is_some_and(|(limit, _)| self.used() - replaced + body.len() as u64 > limit) => (507, Vec::new()),
            "PUT" => {
                let seconds = head.header("X-OC-Mtime").filter(|_| manner.dates).and_then(|seconds| seconds.parse().ok());
                let made = self.store(path, body, seconds);
                if let (Some(_), true, Some(Some(file))) = (seconds, manner.etags, self.nodes.get(path)) {
                    self.confirmed = format!("ETag: {}\r\nX-OC-MTime: accepted\r\n", manner.tag(file));
                }
                (if made { 201 } else { 204 }, Vec::new())
            }
            "GET" => self.nodes.get(path).and_then(Option::as_ref).map_or((404, Vec::new()), |(bytes, ..)| (200, bytes.clone())),
            "DELETE" => (if self.remove(path) { 204 } else { 404 }, Vec::new()),
            _ => (405, Vec::new()),
        }
    }
}

fn serve(stream: &TcpStream, disk: &Mutex<Disk>, manner: Manner, origin: &str) {
    let mut connection = Connection::new(stream).unwrap();
    let Ok(head) = connection.read_head() else { return };
    let Ok(body) = connection.read_body(&head, 1 << 26) else { return };
    let path = percent_decode_str(head.target.trim_end_matches('/')).decode_utf8_lossy().into_owned();
    let (status, body, confirmed) = {
        let mut disk = disk.lock().unwrap();
        let quota = head.method == "PROPFIND" && String::from_utf8_lossy(&body).contains("quota-available-bytes");
        let method = if quota { "QUOTA" } else { head.method.as_str() };
        disk.seen.push((method.to_owned(), path.clone()));
        let answer = disk.answer(&head, method, &path, &body, manner, origin);
        (answer.0, answer.1, std::mem::take(&mut disk.confirmed))
    };
    if status == 0 {
        return;
    }
    let mut reply = format!("HTTP/1.1 {status} WebDAV\r\n{confirmed}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
    reply.extend(body);
    let mut out = stream;
    let _ = out.write_all(&reply);
}
