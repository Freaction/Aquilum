use super::store::{paths, sent, DATE, NOTE};
use super::{at, cloud, credentials, started};
use crate::sync::polled::{folders, Store};
use crate::sync::webdav::server::{Manner, Server, MAIL, NGINX, PASSWORD, SABRE};
use crate::sync::{Remote, RemoteError};
use crate::web_agent::web_agent;

#[test]
fn the_watch_notices_any_change_and_stays_quiet_otherwise() {
    let (server, cloud) = started(MAIL);
    sent(&cloud, "Папка/Заметка.md", "текст");
    let cursor = cloud.snapshot().unwrap().0;

    assert!(!cloud.changed(&cursor).unwrap());
    server.disk().store(&at("Папка/Заметка.md"), "чужой".as_bytes(), None);
    assert!(cloud.changed(&cursor).unwrap());
}

#[test]
fn a_folder_that_vanished_during_the_listing_is_empty_and_a_failing_one_stops_it() {
    let (server, cloud) = started(MAIL);
    sent(&cloud, "Папка/Заметка.md", "текст");
    sent(&cloud, "Другая.md", "текст");

    server.disk().faults.push(("PROPFIND", "/Папка", 404));
    assert_eq!(paths(&cloud), ["Другая.md"]);

    server.disk().faults.extend([("PROPFIND", "/Папка", 500); 4]);
    assert!(matches!(cloud.snapshot(), Err(RemoteError::Failed(_))));
    assert_eq!(paths(&cloud).len(), 2);
}

#[test]
fn a_folder_removed_from_the_cloud_is_made_again_after_the_next_listing() {
    let (server, cloud) = started(MAIL);
    sent(&cloud, "Папка/Заметка.md", "текст");
    server.disk().remove(&at("Папка"));

    assert!(paths(&cloud).is_empty());
    sent(&cloud, "Папка/Новая.md", "текст");

    assert_eq!(server.disk().files(), [at("Папка/Новая.md")]);
}

#[test]
fn answers_about_another_place_stop_the_listing_instead_of_emptying_it() {
    let (_server, cloud) = started(Manner { shift: "/proxy", ..SABRE });

    assert!(matches!(cloud.snapshot(), Err(RemoteError::Failed(text)) if text.contains("чужую папку")));
}

#[test]
fn a_wrong_password_is_a_refused_sign_in_whatever_the_server_calls_it() {
    for manner in [SABRE, MAIL] {
        let server = Server::start(manner);

        assert!(matches!(credentials(&server, "не тот").checked(web_agent("test")).err(), Some(RemoteError::Auth)));
        assert!(credentials(&server, PASSWORD).checked(web_agent("test")).is_ok());

        assert!(server.disk().nodes.contains_key("/dav/Aquilum"));
    }
}

#[test]
fn a_locked_file_is_sent_again() {
    let (server, cloud) = started(MAIL);
    server.disk().faults.push(("PUT", NOTE, 423));

    sent(&cloud, NOTE, "текст");
    assert_eq!(server.disk().count("PUT"), 2);
}

#[test]
fn every_refusal_of_the_server_means_the_same_as_in_every_other_cloud() {
    let failed = || RemoteError::Failed(String::new());
    let meanings = [(401, RemoteError::Auth), (403, RemoteError::Auth), (404, RemoteError::Missing), (409, RemoteError::Stale), (412, RemoteError::Stale), (507, RemoteError::Full), (400, failed()), (405, failed())];
    for (status, meant) in meanings {
        let (server, cloud) = started(MAIL);
        let asked = server.disk().count("PROPFIND");
        server.disk().faults.push(("PROPFIND", NOTE, status));
        let error = cloud.store.meta(NOTE).err().unwrap();
        assert!(std::mem::discriminant(&error) == std::mem::discriminant(&meant), "{status}: ждали {meant:?}, пришло {error:?}");
        assert_eq!(server.disk().count("PROPFIND") - asked, 1, "{status}: окончательный отказ не повторяется");
    }
}

#[test]
fn vaults_are_the_folders_next_to_ours() {
    let server = Server::start(MAIL);
    let base = credentials(&server, PASSWORD).store(web_agent("test"), "").unwrap();
    assert!(folders(&base).unwrap().is_empty());

    assert!(cloud(&server).snapshot().is_err());
    server.disk().store("/dav/Aquilum/Вторая база/Заметка.md", b"x", None);
    server.disk().store("/dav/Aquilum/файл.txt", b"x", None);

    assert_eq!(folders(&base).unwrap(), ["База", "Вторая база"]);
}

#[test]
fn a_server_without_quota_in_its_answer_reports_no_free_space() {
    let (server, cloud) = started(MAIL);

    assert_eq!(cloud.free().unwrap(), None);
    assert_eq!(server.disk().seen.last().map(|(method, _)| method.as_str()), Some("QUOTA"));
}

#[test]
fn free_space_is_read_only_from_a_granted_quota() {
    use crate::sync::webdav::listing::quota;
    let answer = |props: &str, status: &str| {
        format!(r#"<?xml version="1.0" encoding="utf-8"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/Aquilum/</d:href><d:propstat><d:prop>{props}</d:prop><d:status>HTTP/1.1 {status}</d:status></d:propstat></d:response></d:multistatus>"#)
    };
    let mail = answer("<d:quota-available-bytes>0</d:quota-available-bytes><d:quota-used-bytes>0</d:quota-used-bytes>", "200 OK");

    assert_eq!(quota(&mail).unwrap(), Some(0), "так отвечает Облако Mail без места");
    assert_eq!(quota(&answer("<d:quota-available-bytes>5368709120</d:quota-available-bytes>", "200 OK")).unwrap(), Some(5_368_709_120));
    assert_eq!(quota(&answer("<d:quota-available-bytes>-3</d:quota-available-bytes>", "200 OK")).unwrap(), None, "безлимит Nextcloud");
    assert_eq!(quota(&answer("<d:quota-available-bytes/>", "404 Not Found")).unwrap(), None);
    assert_eq!(quota(&answer("<d:quota-available-bytes>7</d:quota-available-bytes>", "404 Not Found")).unwrap(), None);
    assert_eq!(quota(&mail.replace("d:", "D:").replace("xmlns:d", "xmlns:D")).unwrap(), Some(0));
    assert!(quota("<html>места нет</html>").is_err());
}

#[test]
fn a_replacement_in_the_same_second_still_gets_a_version_of_its_own_without_etags() {
    for manner in [NGINX, SABRE, MAIL] {
        let (_server, cloud) = started(manner);
        let first = sent(&cloud, NOTE, "кот");

        let second = cloud.upload(NOTE, &"кит".to_owned(), DATE, Some(&first)).unwrap();

        assert_ne!(second.rev, first.rev, "правка того же размера в ту же секунду не видна другим устройствам");
        let older = crate::sync::RemoteFile { modified: second.modified - 1000, ..second.clone() };
        let unseen = cloud.upload(NOTE, &"кат".to_owned(), DATE, Some(&older));
        if manner.etags {
            assert!(unseen.is_ok());
        } else {
            assert!(matches!(&unseen, Err(RemoteError::Failed(text)) if text.contains("следующим проходом")), "сервер не отметил новую версию, и это не выдано за успех");
        }
    }
}
