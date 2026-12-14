use super::{Account, RemoteError, RemoteResult};
use crate::text::content::{Content, ContentReader};
use serde::de::DeserializeOwned;
use std::io::{self, Read, Write};
use std::ops::Range;
use std::thread;
use std::time::Duration;
use ureq::{Agent, ErrorKind, Response};

const RETRIES: u32 = 3;
pub const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
const COPY_BLOCK: usize = 64 * 1024;

pub enum Body<'a> {
    Empty,
    Json(&'a serde_json::Value),
    Xml(&'static str),
    Bytes(&'a dyn Content, Range<usize>),
}

impl Body<'_> {
    fn resendable(&self) -> bool {
        !matches!(self, Self::Bytes(..))
    }
}

pub struct Dialect {
    pub scheme: &'static str,
    pub refused: fn(u16, Response) -> RemoteError,
}

pub struct Http {
    account: Account,
    agent: Agent,
    dialect: Dialect,
    pause: Duration,
}

enum Fault {
    Passing(Option<Duration>, RemoteError),
    Final(RemoteError),
}

impl Http {
    pub fn new(account: Account, agent: Agent, dialect: Dialect, pause: Duration) -> Self {
        Self { account, agent, dialect, pause }
    }

    pub fn send<T>(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Body<'_>, read: impl Fn(Response) -> RemoteResult<T>) -> RemoteResult<T> {
        let mut renewed = false;
        let mut attempt = 0;
        loop {
            let token = self.account.token()?;
            let fault = match self.request(method, url, &token, headers, &body) {
                Ok(response) => match read(response) {
                    Err(RemoteError::Offline(message)) if body.resendable() => Fault::Passing(None, RemoteError::Offline(message)),
                    read => return read,
                },
                Err(ureq::Error::Status(401, _)) if !renewed => {
                    self.account.renew()?;
                    renewed = true;
                    continue;
                }
                Err(error) => self.fault(error, body.resendable()),
            };
            match fault {
                Fault::Passing(after, _) if attempt < RETRIES => {
                    thread::sleep(after.unwrap_or(self.pause * 2u32.pow(attempt)).min(LONGEST_PAUSE));
                    attempt += 1;
                }
                Fault::Passing(_, error) | Fault::Final(error) => return Err(error),
            }
        }
    }

    fn request(&self, method: &str, url: &str, token: &str, headers: &[(&str, &str)], body: &Body<'_>) -> Result<Response, ureq::Error> {
        let mut request = self.agent.request(method, url).set("Authorization", &format!("{} {token}", self.dialect.scheme));
        for (name, value) in headers {
            request = request.set(name, value);
        }
        match body {
            Body::Empty => request.call(),
            Body::Json(value) => request.set("Content-Type", "application/json").send_string(&value.to_string()),
            Body::Xml(text) => request.set("Content-Type", "application/xml; charset=utf-8").send_string(text),
            Body::Bytes(content, range) => request
                .set("Content-Type", "application/octet-stream")
                .set("Content-Length", &range.len().to_string())
                .send(ContentReader::range(*content, range.clone())),
        }
    }

    fn fault(&self, error: ureq::Error, resendable: bool) -> Fault {
        match error {
            ureq::Error::Status(401, _) => Fault::Final(RemoteError::Auth),
            ureq::Error::Status(status @ (423 | 425 | 429 | 500..=506 | 508..=599), response) => Fault::Passing(retry_after(&response), (self.dialect.refused)(status, response)),
            ureq::Error::Status(status, response) => Fault::Final((self.dialect.refused)(status, response)),
            ureq::Error::Transport(transport) => {
                let passing = matches!(transport.kind(), ErrorKind::Dns | ErrorKind::ConnectionFailed) || resendable && transport.kind() == ErrorKind::Io;
                let error = RemoteError::transport(transport);
                if passing { Fault::Passing(None, error) } else { Fault::Final(error) }
            }
        }
    }
}

fn retry_after(response: &Response) -> Option<Duration> {
    response.header("Retry-After").and_then(|value| value.trim().parse().ok()).map(Duration::from_secs)
}

pub fn json<T: DeserializeOwned>(response: Response) -> RemoteResult<T> {
    serde_json::from_reader(response.into_reader()).map_err(|error| match error.is_io() {
        true => RemoteError::Offline(error.to_string()),
        false => RemoteError::Failed(error.to_string()),
    })
}

pub fn copy(from: &mut dyn Read, to: &mut dyn Write) -> RemoteResult<()> {
    let mut block = [0; COPY_BLOCK];
    loop {
        match from.read(&mut block) {
            Ok(0) => return Ok(()),
            Ok(read) => to.write_all(&block[..read])?,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(RemoteError::Offline(error.to_string())),
        }
    }
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod tests;
