use super::types::{Entry, Page};
use crate::sync::http::{Dialect, Http, FIRST_PAUSE};
use crate::sync::{Account, RemoteError, RemoteResult};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::time::Duration;
use ureq::{Agent, Response};

pub use crate::sync::http::{copy, json, Body};

const RPC: &str = "https://api.dropboxapi.com/2/";
pub const CONTENT: &str = "https://content.dropboxapi.com/2/";

pub struct Api {
    http: Http,
    rpc: &'static str,
}

#[derive(Deserialize)]
struct Failure {
    error_summary: String,
}

impl Api {
    pub fn new(account: Account, agent: Agent) -> Self {
        Self::at(RPC, account, agent, FIRST_PAUSE)
    }

    pub fn at(rpc: &'static str, account: Account, agent: Agent, pause: Duration) -> Self {
        Self { http: Http::new(account, agent, Dialect { scheme: "Bearer", refused }, pause), rpc }
    }

    pub fn rpc<T: DeserializeOwned>(&self, route: &str, arg: &Value) -> RemoteResult<T> {
        self.http.send("POST", &format!("{}{route}", self.rpc), &[], Body::Json(arg), json)
    }

    pub fn pages(&self, mut page: Page, mut visit: impl FnMut(Entry) -> RemoteResult<()>) -> RemoteResult<String> {
        loop {
            for entry in page.entries {
                visit(entry)?;
            }
            if !page.has_more {
                return Ok(page.cursor);
            }
            page = self.rpc("files/list_folder/continue", &json!({ "cursor": page.cursor }))?;
        }
    }

    pub fn call(&self, url: &str, arg: Option<&Value>, body: Body<'_>) -> RemoteResult<Response> {
        let arg = arg.map(ascii_json);
        let headers: Vec<(&str, &str)> = arg.iter().map(|arg| ("Dropbox-API-Arg", arg.as_str())).collect();
        self.http.send("POST", url, &headers, body, Ok)
    }
}

fn refused(status: u16, response: Response) -> RemoteError {
    match status {
        409 => conflict(response),
        _ => RemoteError::Failed(format!("Dropbox {status}: {}", response.into_string().unwrap_or_default())),
    }
}

fn conflict(response: Response) -> RemoteError {
    let summary = serde_json::from_reader::<_, Failure>(response.into_reader()).map(|failure| failure.error_summary).unwrap_or_default();
    if summary.starts_with("reset") || summary.contains("not_found") {
        RemoteError::Missing
    } else if summary.contains("conflict") {
        RemoteError::Stale
    } else if summary.contains("insufficient_space") {
        RemoteError::Full
    } else {
        RemoteError::Failed(format!("Dropbox: {summary}"))
    }
}

pub fn ascii_json(value: &Value) -> String {
    let mut out = String::new();
    for symbol in value.to_string().chars() {
        if symbol < '\u{7f}' {
            out.push(symbol);
        } else {
            for unit in symbol.encode_utf16(&mut [0; 2]) {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out
}
