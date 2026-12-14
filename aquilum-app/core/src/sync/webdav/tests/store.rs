use super::{at, cloud, started, ROOT};
use crate::sync::polled::Store;
use crate::sync::webdav::server::{Manner, Server, MAIL, NGINX, SABRE, SHAREPOINT};
use crate::sync::{Remote, RemoteError, RemoteFile};

const MANNERS: [Manner; 4] = [SABRE, MAIL, NGINX, SHAREPOINT];
const NAMES: [&str; 6] = ["Заметка.md", "Папка/Вложенная заметка.md", "Папка/Глубже/100% #1?.md", "a+b & c.md", "Файл без расширения", ".trash/Удалённое.md"];
pub const DATE: u64 = 1_767_225_600_000;
pub const NOTE: &str = "Заметка.md";

pub fn paths(remote: &impl Remote) -> Vec<String> {
    let mut paths: Vec<String> = remote.snapshot().unwrap().1.into_iter().map(|file| file.path).collect();
    paths.sort();
    paths
}

pub fn sent(remote: &impl Remote, path: &str, text: &str) -> RemoteFile {
    remote.upload(path, &text.to_owned(), DATE, None).unwrap()
}

fn stale(sent: Result<RemoteFile, RemoteError>) -> bool {
    matches!(sent, Err(RemoteError::Stale))
}

#[test]
fn the_first_listing_makes_every_missing_folder_once() {
    let server = Server::start(MAIL);
    let cloud = cloud(&server);

    assert!(matches!(cloud.snapshot(), Err(RemoteError::Missing)));
    assert!(cloud.snapshot().unwrap().1.is_empty() && cloud.snapshot().unwrap().1.is_empty());

    assert!(server.disk().nodes.contains_key(ROOT));
    assert_eq!(server.disk().count("MKCOL"), 5);
}

#[test]
fn names_of_any_kind_come_back_as_they_were_sent() {
    for manner in MANNERS {
        let (server, cloud) = started(manner);
        NAMES.iter().for_each(|name| drop(sent(&cloud, name, name)));
        let mut expected = NAMES.map(str::to_owned);
        expected.sort();

        assert_eq!(paths(&cloud), expected);
        for file in cloud.snapshot().unwrap().1 {
            let mut bytes = Vec::new();
            cloud.download(&file, &mut bytes).unwrap();
            assert_eq!(String::from_utf8(bytes).unwrap(), file.path);
            assert_eq!(server.disk().text(&at(&file.path)).as_deref(), Some(file.path.as_str()));
        }
    }
}

#[test]
fn an_empty_file_is_a_file() {
    let (_server, cloud) = started(MAIL);

    assert_eq!(sent(&cloud, "Пустой.md", "").size, 0);

    let mut bytes = vec![1];
    cloud.download(&cloud.find("Пустой.md").unwrap().unwrap(), &mut bytes).unwrap();
    assert_eq!((bytes, paths(&cloud)), (vec![1], vec!["Пустой.md".to_owned()]));
}

#[test]
fn the_version_is_the_tag_as_given_or_the_date_with_the_size() {
    let shapes: [(Manner, fn(&RemoteFile) -> bool); 3] =
        [(SABRE, |file| file.rev.starts_with('"')), (MAIL, |file| file.rev.len() == 40), (NGINX, |file| file.rev == format!("{}-{}", file.modified, file.size))];
    for (manner, shaped) in shapes {
        let (_server, cloud) = started(manner);
        let first = sent(&cloud, NOTE, "текст");

        let second = cloud.upload(NOTE, &"новый текст".to_owned(), DATE + 5000, Some(&first)).unwrap();

        assert!(shaped(&first) && shaped(&second) && first.rev != second.rev);
        assert_eq!(cloud.snapshot().unwrap().1[0].rev, second.rev);
    }
}

#[test]
fn the_date_of_a_file_travels_where_the_server_takes_it() {
    for (manner, kept) in [(SABRE, true), (MAIL, false)] {
        let (_server, cloud) = started(manner);

        let file = sent(&cloud, NOTE, "текст");

        assert_eq!((file.modified == DATE, file.modified > 0), (kept, true));
    }
}

#[test]
fn a_new_file_does_not_replace_one_that_appeared_meanwhile() {
    for manner in MANNERS {
        let (server, cloud) = started(manner);
        server.disk().store(&at(NOTE), "чужой".as_bytes(), None);

        assert!(stale(cloud.upload(NOTE, &"мой".to_owned(), DATE, None)));

        assert_eq!(server.disk().text(&at(NOTE)).as_deref(), Some("чужой"));
    }
}

#[test]
fn a_replacement_and_a_delete_stop_when_the_cloud_version_is_not_the_known_one() {
    for manner in MANNERS {
        let (server, cloud) = started(manner);
        let known = sent(&cloud, NOTE, "текст");
        server.disk().store(&at(NOTE), "чужой".as_bytes(), None);

        assert!(stale(cloud.upload(NOTE, &"мой".to_owned(), DATE, Some(&known))));
        assert!(matches!(cloud.delete(&known), Err(RemoteError::Stale)));
        assert_eq!(server.disk().text(&at(NOTE)).as_deref(), Some("чужой"));

        server.disk().remove(&at(NOTE));
        assert!(stale(cloud.upload(NOTE, &"мой".to_owned(), DATE, Some(&known))));
        cloud.delete(&known).unwrap();
        assert!(server.disk().files().is_empty());
    }
}

#[test]
fn a_delete_of_the_known_version_removes_the_file() {
    for manner in MANNERS {
        let (server, cloud) = started(manner);

        cloud.delete(&sent(&cloud, NOTE, "текст")).unwrap();

        assert!(server.disk().files().is_empty() && cloud.find(NOTE).unwrap().is_none());
    }
}

#[test]
fn a_server_that_checks_conditions_refuses_what_slipped_past_our_own_check() {
    let (server, cloud) = started(SABRE);
    let known = sent(&cloud, NOTE, "текст");
    server.disk().store(&at(NOTE), "чужой".as_bytes(), None);

    assert!(stale(cloud.store.put(NOTE, &"мой".to_owned(), DATE, Some(&known))));
    assert!(matches!(cloud.store.remove(&known), Err(RemoteError::Stale)));
    server.disk().faults.push(("PUT", "Новая.md", 412));
    assert!(stale(cloud.upload("Новая.md", &"мой".to_owned(), DATE, None)));

    assert_eq!(server.disk().files(), [at(NOTE)]);
    assert_eq!(server.disk().text(&at(NOTE)).as_deref(), Some("чужой"));
}

#[test]
fn a_server_that_confirms_the_upload_is_not_asked_about_the_file_again() {
    for (manner, asked) in [(SABRE, 2), (MAIL, 3)] {
        let (server, cloud) = started(manner);
        let before = server.disk().seen.len();

        let sent = sent(&cloud, NOTE, "текст");

        assert_eq!(server.disk().seen.len() - before, asked);
        let listed = cloud.snapshot().unwrap().1.remove(0);
        assert_eq!((sent.rev, sent.size, sent.modified, sent.id), (listed.rev, listed.size, listed.modified, listed.id), "ответ сервера и список расходятся");
    }
}
