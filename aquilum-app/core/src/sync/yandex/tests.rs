use super::{app_folder, folders, Yandex, CLIENT};
use crate::sync::mock::{self, untouched, Reply, Request};
use crate::sync::{Remote, RemoteError, RemoteFile};
use crate::web_agent::web_agent;
use std::collections::HashMap;
use std::time::Duration;

const MISSING: &str = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const EXISTS: &str = "HTTP/1.1 409 Conflict\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const NEW_ABC: &str = r#"{"name":"Новая.md","type":"file","resource_id":"r9","revision":9,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","size":3,"modified":"2026-01-01T00:00:01+00:00"}"#;
const REVISION_5: &str = r#"{"name":"Заметка.md","type":"file","resource_id":"r1","revision":5,"sha256":"aa","size":1,"modified":"2026-01-01T00:00:00+00:00"}"#;
const REVISION_6: &str = r#"{"name":"Заметка.md","type":"file","resource_id":"r1","revision":6,"sha256":"bb","size":1,"modified":"2026-01-01T00:00:00+00:00"}"#;

fn disk(replies: Vec<Reply>, folder: &str) -> (Yandex, std::thread::JoinHandle<(Vec<Request>, std::net::TcpListener)>, tempfile::TempDir) {
    let directory = tempfile::tempdir().unwrap();
    let (url, server) = mock::cloud("/v1/disk", "OAuth token", replies);
    let disk = Yandex::at(url, mock::account(CLIENT, directory.path()), web_agent("test"), folder, Duration::from_millis(1), Duration::from_millis(1));
    (disk, server, directory)
}

fn query(target: &str) -> (String, HashMap<String, String>) {
    let (route, query) = target.split_once('?').unwrap_or((target, ""));
    (route.to_owned(), url::form_urlencoded::parse(query.as_bytes()).into_owned().collect())
}

fn calls(requests: &[Request]) -> Vec<(String, String, String)> {
    requests
        .iter()
        .map(|(method, target, _)| {
            let (route, params) = query(target);
            (method.clone(), route, params.get("path").cloned().unwrap_or_default())
        })
        .collect()
}

fn known(path: &str, rev: &str) -> RemoteFile {
    RemoteFile { path: path.into(), id: "r1".into(), rev: rev.into(), checksum: String::new(), size: 1, modified: 0 }
}

const LISTED: &str = r#"{"_embedded":{"total":2,"items":[
    {"name":"a.md","type":"file","resource_id":"r1","revision":11,"sha256":"aa","size":1,"modified":"2026-01-01T00:00:01+00:00"},
    {"name":"b.md","type":"file","resource_id":"r2","revision":12,"sha256":"bb","size":2,"modified":"2026-01-01T00:00:02+00:00"}]}}"#;

fn cursors(listings: &[&'static str]) -> Vec<String> {
    let replies = listings.iter().flat_map(|listing| [Reply::Json("{}"), Reply::Json(listing)]).collect();
    let (disk, server, _directory) = disk(replies, "База");
    let cursors = listings.iter().map(|_| disk.snapshot().unwrap().0).collect();
    server.join().unwrap();
    cursors
}

#[test]
fn the_cursor_stays_the_same_while_nothing_in_the_folder_changes() {
    let reordered = r#"{"_embedded":{"total":2,"items":[
        {"name":"b.md","type":"file","resource_id":"r2","revision":12,"sha256":"bb","size":2,"modified":"2026-01-01T00:00:02+00:00"},
        {"name":"a.md","type":"file","resource_id":"r1","revision":11,"sha256":"aa","size":1,"modified":"2026-01-01T00:00:01+00:00"}]}}"#;

    let cursors = cursors(&[LISTED, LISTED, reordered]);

    assert!(!cursors[0].is_empty());
    assert!(cursors.iter().all(|cursor| *cursor == cursors[0]), "{cursors:?}");
}

#[test]
fn the_check_for_changes_starts_no_pass_until_the_folder_really_changes() {
    let edited = r#"{"_embedded":{"total":1,"items":[
        {"name":"a.md","type":"file","resource_id":"r1","revision":13,"sha256":"cc","size":1,"modified":"2026-01-01T00:00:01+00:00"}]}}"#;
    let replies = vec![Reply::Json("{}"), Reply::Json(LISTED), Reply::Json(LISTED), Reply::Json(LISTED), Reply::Json(edited)];
    let (disk, server, _directory) = disk(replies, "База");

    let (cursor, files) = disk.snapshot().unwrap();
    assert_eq!(files.len(), 2);

    assert_eq!([disk.changed(&cursor).unwrap(), disk.changed(&cursor).unwrap(), disk.changed(&cursor).unwrap()], [false, false, true]);
    assert_eq!(server.join().unwrap().0.len(), 5);
}

#[test]
fn any_change_in_the_folder_changes_the_cursor() {
    let edited = r#"{"_embedded":{"total":2,"items":[
        {"name":"a.md","type":"file","resource_id":"r1","revision":13,"sha256":"cc","size":1,"modified":"2026-01-01T00:00:01+00:00"},
        {"name":"b.md","type":"file","resource_id":"r2","revision":12,"sha256":"bb","size":2,"modified":"2026-01-01T00:00:02+00:00"}]}}"#;
    let removed = r#"{"_embedded":{"total":1,"items":[
        {"name":"b.md","type":"file","resource_id":"r2","revision":12,"sha256":"bb","size":2,"modified":"2026-01-01T00:00:02+00:00"}]}}"#;
    let renamed = r#"{"_embedded":{"total":2,"items":[
        {"name":"c.md","type":"file","resource_id":"r1","revision":11,"sha256":"aa","size":1,"modified":"2026-01-01T00:00:01+00:00"},
        {"name":"b.md","type":"file","resource_id":"r2","revision":12,"sha256":"bb","size":2,"modified":"2026-01-01T00:00:02+00:00"}]}}"#;
    let added = r#"{"_embedded":{"total":3,"items":[
        {"name":"a.md","type":"file","resource_id":"r1","revision":11,"sha256":"aa","size":1,"modified":"2026-01-01T00:00:01+00:00"},
        {"name":"b.md","type":"file","resource_id":"r2","revision":12,"sha256":"bb","size":2,"modified":"2026-01-01T00:00:02+00:00"},
        {"name":"d.md","type":"file","resource_id":"r4","revision":14,"sha256":"dd","size":4,"modified":"2026-01-01T00:00:04+00:00"}]}}"#;

    let cursors = cursors(&[LISTED, edited, removed, renamed, added]);

    for (index, cursor) in cursors.iter().enumerate().skip(1) {
        assert_ne!(*cursor, cursors[0], "изменение {index} не заметно");
    }
}

#[test]
fn the_list_walks_every_folder_and_every_page() {
    let first = r#"{"_embedded":{"total":3,"items":[
        {"name":"Папка","type":"dir"},
        {"name":"a.md","type":"file","resource_id":"r1","revision":11,"sha256":"aa","size":1,"modified":"2026-01-01T00:00:01+00:00"}]}}"#;
    let second = r#"{"_embedded":{"total":3,"items":[{"name":"b.md","type":"file","resource_id":"r2","revision":12,"sha256":"bb","size":2,"modified":"2026-01-01T00:00:02+00:00"}]}}"#;
    let nested = r#"{"_embedded":{"total":1,"items":[{"name":"c.md","type":"file","resource_id":"r3","revision":13,"sha256":"cc","size":3,"modified":"2026-01-01T00:00:03+00:00"}]}}"#;
    let (disk, server, _directory) = disk(vec![Reply::Json(first), Reply::Json(second), Reply::Json(nested)], "База");

    let mut files = disk.list().unwrap();

    files.sort_by(|left, right| left.path.cmp(&right.path));
    let seen: Vec<(&str, &str, &str, u64, u64)> = files.iter().map(|file| (file.path.as_str(), file.rev.as_str(), file.checksum.as_str(), file.size, file.modified)).collect();
    assert_eq!(seen, [("a.md", "11", "aa", 1, 1_767_225_601_000), ("b.md", "12", "bb", 2, 1_767_225_602_000), ("Папка/c.md", "13", "cc", 3, 1_767_225_603_000)]);
    let (requests, _) = server.join().unwrap();
    let offsets: Vec<(String, String)> = requests.iter().map(|(_, target, _)| query(target).1).map(|params| (params["path"].clone(), params["offset"].clone())).collect();
    assert_eq!(offsets, [("app:/База".into(), "0".into()), ("app:/База".into(), "2".into()), ("app:/База/Папка".into(), "0".into())]);
}

#[test]
fn a_new_file_gets_its_folders_and_waits_until_the_disk_shows_it() {
    let replies = vec![Reply::Json("{}"), Reply::Json("{}"), Reply::Link("/upload/1"), Reply::Json("{}"), Reply::Raw(MISSING), Reply::Json(NEW_ABC)];
    let (disk, server, _directory) = disk(replies, "База");
    let text: &[u8] = b"abc";

    let uploaded = disk.upload("Папка/Вложенная/Новая.md", &text, 0, None).unwrap();

    assert_eq!((uploaded.path.as_str(), uploaded.rev.as_str(), uploaded.checksum.as_str()), ("Папка/Вложенная/Новая.md", "9", ABC));
    let (requests, _) = server.join().unwrap();
    let expected = [
        ("PUT", "/v1/disk/resources", "app:/База/Папка"),
        ("PUT", "/v1/disk/resources", "app:/База/Папка/Вложенная"),
        ("GET", "/v1/disk/resources/upload", "app:/База/Папка/Вложенная/Новая.md"),
        ("PUT", "/upload/1", ""),
        ("GET", "/v1/disk/resources", "app:/База/Папка/Вложенная/Новая.md"),
        ("GET", "/v1/disk/resources", "app:/База/Папка/Вложенная/Новая.md"),
    ];
    let expected: Vec<(String, String, String)> = expected.iter().map(|(a, b, c)| ((*a).into(), (*b).into(), (*c).into())).collect();
    assert_eq!(calls(&requests), expected);
    assert_eq!(query(&requests[2].1).1["overwrite"], "false");
    assert_eq!(requests[3].2, b"abc");
}

#[test]
fn a_file_changed_on_the_disk_is_not_overwritten() {
    let (disk, server, _directory) = disk(vec![Reply::Json(REVISION_6)], "База");
    let text: &[u8] = b"abc";

    let sent = disk.upload("Заметка.md", &text, 0, Some(&known("Заметка.md", "5")));

    assert!(matches!(sent, Err(RemoteError::Stale)), "{:?}", sent.err());
    assert_eq!(untouched(server), 1);
}

#[test]
fn a_new_file_does_not_replace_one_that_appeared_meanwhile() {
    let (disk, server, _directory) = disk(vec![Reply::Raw(EXISTS)], "База");
    let text: &[u8] = b"abc";

    let sent = disk.upload("Заметка.md", &text, 0, None);

    assert!(matches!(sent, Err(RemoteError::Stale)), "{:?}", sent.err());
    assert_eq!(untouched(server), 1);
}

#[test]
fn deleting_checks_the_version_first() {
    let (disk, server, _directory) = disk(vec![Reply::Raw(MISSING), Reply::Json(REVISION_6), Reply::Json(REVISION_5), Reply::Raw("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")], "База");
    let note = known("Заметка.md", "5");

    assert!(disk.delete(&note).is_ok(), "уже удалённый файл — не ошибка");
    assert!(matches!(disk.delete(&note), Err(RemoteError::Stale)), "изменённый файл не удаляется");
    assert!(disk.delete(&note).is_ok());

    let (requests, _) = server.join().unwrap();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[3].0, "DELETE");
    assert_eq!(query(&requests[3].1).1["permanently"], "false");
}

#[test]
fn the_account_is_known_by_its_app_folder() {
    let (disk, server, _directory) = disk(vec![Reply::Json(r#"{"resource_id":"1130000012345:9a8b7c"}"#)], "");

    assert_eq!(app_folder(&disk).unwrap(), "1130000012345:9a8b7c");
    let requests = server.join().unwrap().0;
    assert_eq!(calls(&requests)[0], ("GET".to_owned(), "/v1/disk/resources".to_owned(), "app:/".to_owned()));
    assert_eq!(query(&requests[0].1).1["fields"], "resource_id");
}

#[test]
fn vaults_are_the_folders_of_the_app_folder() {
    let listing = r#"{"_embedded":{"total":4,"items":[
        {"name":"NeuroNet","type":"dir"},{"name":".obsidian","type":"dir"},
        {"name":"Заметка.md","type":"file"},{"name":"aquilum","type":"dir"}]}}"#;
    let (disk, server, _directory) = disk(vec![Reply::Json(listing)], "");

    assert_eq!(folders(&disk).unwrap(), ["NeuroNet", ".obsidian", "aquilum"]);
    assert_eq!(calls(&server.join().unwrap().0)[0].2, "app:/");
}

#[test]
fn the_checksum_is_the_sha256_the_disk_reports() {
    let (disk, server, _directory) = disk(Vec::new(), "База");
    let text: &[u8] = b"abc";

    assert_eq!(disk.checksum(&text).unwrap(), ABC);
    assert_eq!(untouched(server), 0);
}
