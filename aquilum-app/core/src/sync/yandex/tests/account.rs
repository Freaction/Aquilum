use super::*;
use crate::sync::mock::refused;
use crate::sync::polled::folders;
use crate::sync::yandex::app_folder;

#[test]
fn the_account_is_known_by_its_app_folder() {
    let (disk, server, _directory) = disk(vec![Reply::Json(r#"{"resource_id":"1130000012345:9a8b7c"}"#)], "");

    assert_eq!(app_folder(&disk.store).unwrap(), "1130000012345:9a8b7c");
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

    assert_eq!(folders(&disk.store).unwrap(), ["NeuroNet", ".obsidian", "aquilum"]);
    assert_eq!(calls(&server.join().unwrap().0)[0].2, "app:/");
}

#[test]
fn the_checksum_is_the_sha256_the_disk_reports() {
    let (disk, server, _directory) = disk(Vec::new(), "База");
    let text: &[u8] = b"abc";

    assert_eq!(disk.checksum(&text).unwrap(), ABC);
    assert_eq!(untouched(server), 0);
}

#[test]
fn free_space_is_what_the_disk_has_left() {
    let replies = vec![Reply::Json(r#"{"total_space":1000,"used_space":1200}"#), Reply::Json(r#"{"total_space":1000,"used_space":400}"#)];
    let (disk, server, _directory) = disk(replies, "База");

    assert_eq!(disk.free().unwrap(), Some(0));
    assert_eq!(disk.free().unwrap(), Some(600));
    let requests = server.join().unwrap().0;
    assert_eq!((calls(&requests)[0].1.as_str(), query(&requests[0].1).1["fields"].as_str()), ("/v1/disk", "total_space,used_space"));
}

#[test]
fn a_disk_that_hides_its_quota_leaves_free_space_unknown() {
    let forbidden = r#"{"error":"ForbiddenError","description":"Forbidden","message":"Доступ запрещён."}"#;
    let (disk, server, _directory) = disk(vec![refused("403 Forbidden", forbidden)], "База");

    assert_eq!(disk.free().unwrap(), None);
    assert_eq!(untouched(server), 1);
}
