use super::{at, started};
use crate::sync::tests::device::{Device, EVERYTHING, NOTES_ONLY};
use crate::sync::webdav::server::{Server, MAIL, PASSWORD, SABRE, USER};
use crate::sync::{Cloud, Problem, SyncService, SyncStatus};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const DELETED_AT: u64 = 1_767_225_600_000;
const TRASHED: &str = ".trash/Старое.md";

fn until(what: &str, condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(20), "не дождались: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_date_of_a_deletion_travels_where_the_server_keeps_dates() {
    for (manner, kept) in [(SABRE, true), (MAIL, false)] {
        let (_server, cloud) = started(manner);
        let (laptop, phone) = (Device::with(EVERYTHING), Device::with(EVERYTHING));
        laptop.write(TRASHED, "удалённое");
        laptop.set_modified(TRASHED, DELETED_AT);

        laptop.sync(&cloud);
        phone.sync(&cloud);

        assert_eq!(phone.read(TRASHED).as_deref(), Some("удалённое"));
        assert_eq!(phone.modified(TRASHED) == DELETED_AT, kept);
    }
}

#[test]
fn a_quiet_pass_only_lists_the_cloud() {
    let (server, cloud) = started(MAIL);
    let device = Device::with(EVERYTHING);
    device.write("Папка/Заметка.md", "текст");
    device.write(TRASHED, "удалённое");
    device.sync(&cloud);
    let before = server.disk().seen.len();

    let outcome = device.sync(&cloud);

    let asked: Vec<_> = server.disk().seen[before..].iter().map(|(method, path)| (method.clone(), path.clone())).collect();
    assert_eq!((outcome.progress.total, asked.iter().all(|(method, _)| method == "PROPFIND"), asked.len()), (0, true, 3), "{asked:?}");
}

fn connected(server: &Server, device: &Device, cloud: Cloud, password: &str) -> (SyncService, tempfile::TempDir) {
    let data = tempfile::tempdir().unwrap();
    let service = SyncService::new(data.path(), cloud);
    service.start(Arc::downgrade(&device.core), Vec::new());
    service.set_vault(Some((device.root.clone(), NOTES_ONLY)), 0);
    let folder = if cloud == Cloud::Webdav { "/dav/Aquilum" } else { "" };
    service.sign_in(&device.core, &format!("{}{folder}", server.address), USER, password, false).unwrap();
    (service, data)
}

#[test]
fn signing_in_with_a_password_connects_the_cloud_and_sends_the_vault() {
    for (cloud, manner, folder) in [(Cloud::Webdav, MAIL, "/dav/Aquilum"), (Cloud::Nextcloud, SABRE, "/remote.php/dav/files/user@mail.ru/Aquilum")] {
        let (server, device) = (Server::start(manner), Device::new());
        device.write("Заметка.md", "текст");

        let (service, _data) = connected(&server, &device, cloud, PASSWORD);

        until("заметка в облаке", || server.disk().text(&format!("{folder}/vault/Заметка.md")).as_deref() == Some("текст"));
        until("проход закончился", || service.status() == SyncStatus::Ready);
        assert_eq!(service.vaults().unwrap(), ["vault"]);
        service.close();
    }
}

#[test]
fn a_wrong_password_leaves_the_cloud_off_with_the_reason() {
    let (server, device) = (Server::start(MAIL), Device::new());
    device.write("Заметка.md", "текст");

    let (service, _data) = connected(&server, &device, Cloud::Webdav, "не тот");

    until("вход отклонён", || service.status() == SyncStatus::Off(Some(Problem::Login)));
    assert!(server.disk().files().is_empty() && at("").starts_with("/dav"));
    service.close();
}
