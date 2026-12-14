use super::{json, Body, Dialect, Http};
use crate::sync::mock::{self, Reply};
use crate::sync::yandex::CLIENT;
use crate::sync::RemoteError;
use crate::web_agent::web_agent;
use std::time::Duration;

const LOCKED: &str = "HTTP/1.1 423 Locked\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

fn refused(status: u16, _: ureq::Response) -> RemoteError {
    RemoteError::Failed(status.to_string())
}

#[test]
fn a_locked_file_is_asked_again_once_the_lock_is_gone() {
    let directory = tempfile::tempdir().unwrap();
    let (url, server) = mock::cloud("/disk", "OAuth token", vec![Reply::Raw(LOCKED), Reply::Raw(LOCKED), Reply::Json("{}")]);
    let http = Http::new(mock::account(CLIENT, directory.path()), web_agent("test"), Dialect { scheme: "OAuth", refused }, Duration::from_millis(1));

    let answer = http.send("GET", url, &[], Body::Empty, json::<serde_json::Value>);

    assert!(answer.is_ok(), "{:?}", answer.err());
    assert_eq!(mock::untouched(server), 3);
}
