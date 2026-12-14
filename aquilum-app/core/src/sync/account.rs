use super::oauth::{Client, Tokens};
use super::remote::RemoteError;
use crate::files::document::write_content_atomic;
use crate::history::store::millis;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use ureq::Agent;

const MARGIN_MS: u64 = 60_000;

pub struct Account {
    client: Option<Client>,
    agent: Agent,
    path: PathBuf,
    tokens: Mutex<Tokens>,
}

impl Account {
    pub fn new(client: Client, agent: Agent, path: PathBuf, tokens: Tokens) -> io::Result<Self> {
        save(&path, &tokens)?;
        Ok(Self { client: Some(client), agent, path, tokens: Mutex::new(tokens) })
    }

    pub fn fixed(agent: Agent, access: String) -> Self {
        let tokens = Tokens { access, refresh: String::new(), expires: u64::MAX };
        Self { client: None, agent, path: PathBuf::new(), tokens: Mutex::new(tokens) }
    }

    pub fn open(client: Client, agent: Agent, path: PathBuf) -> io::Result<Option<Self>> {
        Ok(load(&path)?.map(|tokens| Self { client: Some(client), agent, path, tokens: Mutex::new(tokens) }))
    }

    pub fn token(&self) -> Result<String, RemoteError> {
        let mut tokens = self.tokens.lock().expect("токены облака");
        if tokens.expires > millis(SystemTime::now()) + MARGIN_MS {
            return Ok(tokens.access.clone());
        }
        self.refresh(&mut tokens)
    }

    pub fn renew(&self) -> Result<String, RemoteError> {
        self.refresh(&mut self.tokens.lock().expect("токены облака"))
    }

    fn refresh(&self, tokens: &mut Tokens) -> Result<String, RemoteError> {
        let client = self.client.ok_or(RemoteError::Auth)?;
        let saved: Tokens = load(&self.path)?.ok_or(RemoteError::Auth)?;
        *tokens = if saved.refresh == tokens.refresh {
            let fresh = client.refresh(&self.agent, &tokens.refresh)?;
            save(&self.path, &fresh)?;
            fresh
        } else {
            saved
        };
        Ok(tokens.access.clone())
    }
}

pub fn load<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn save(path: &Path, secret: &impl Serialize) -> io::Result<()> {
    let json = serde_json::to_string(secret)?;
    write_content_atomic(path, &json, None).map(|_| ()).map_err(|error| io::Error::other(error.to_string()))
}
