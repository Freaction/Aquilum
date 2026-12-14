mod answers;
mod devices;
mod faults;
pub mod lab;
mod store;

use super::server::{Manner, Server, PASSWORD, USER};
use super::{Credentials, Webdav};
use crate::sync::polled::Polled;
use crate::sync::{Remote, RemoteError};
use crate::web_agent::web_agent;
use std::time::Duration;

const QUICK: Duration = Duration::from_millis(1);
pub const ROOT: &str = "/dav/Aquilum/База";

pub fn credentials(server: &Server, password: &str) -> Credentials {
    Credentials::new(super::ANY, &format!("{}/dav/Aquilum", server.address), USER, password).unwrap()
}

pub fn cloud(server: &Server) -> Polled<Webdav> {
    Polled::new(credentials(server, PASSWORD).store_at(web_agent("test"), "База", QUICK).unwrap(), QUICK)
}

pub fn started(manner: Manner) -> (Server, Polled<Webdav>) {
    let server = Server::start(manner);
    let cloud = cloud(&server);
    assert!(matches!(cloud.snapshot(), Err(RemoteError::Missing)));
    (server, cloud)
}

pub fn at(path: &str) -> String {
    format!("{ROOT}/{path}")
}
