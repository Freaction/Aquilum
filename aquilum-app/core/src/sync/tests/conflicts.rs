use super::device::{Device, EVERYTHING, NOTES_ONLY};
use super::fake::FakeRemote;
use crate::settings::models::SyncSettings;
use crate::sync::Records;

const NOTE: &str = "Тест.md";
const TABLE: &str = "| a | b |\n| --- | --- |\n<!--q-table:{\"merges\":[],\"cols\":[286,285]}-->\n\nтекст\n";
const WITH_ROWS: &str = "| a | b |\n| --- | --- |\n<!--q-table:{\"merges\":[],\"rows\":[55,60],\"cols\":[286,285]}-->\n\nтекст\n";
const LINES: &str = "один\nдва\nтри\n";

fn devices(scope: SyncSettings) -> (FakeRemote, Device, Device) {
    let (laptop, phone) = (Device::with(scope), Device::with(scope));
    laptop.keep_history();
    phone.keep_history();
    (FakeRemote::default(), laptop, phone)
}

fn shared(scope: SyncSettings, text: &str) -> (FakeRemote, Device, Device) {
    let (remote, laptop, phone) = devices(scope);
    laptop.save(NOTE, text);
    laptop.sync(&remote);
    phone.sync(&remote);
    (remote, laptop, phone)
}

fn after_lost_records(laptop: &Device, remote: &FakeRemote) -> Records {
    let fresh = Records::memory().unwrap();
    let outcome = laptop.sync_on(remote, &fresh);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed.iter().map(|(path, error)| format!("{path}: {error}")).collect::<Vec<_>>());
    fresh
}

#[test]
fn without_records_a_newer_cloud_version_arrives_without_a_copy() {
    let (remote, laptop, phone) = shared(EVERYTHING, TABLE);
    phone.save(NOTE, WITH_ROWS);
    phone.sync(&remote);

    after_lost_records(&laptop, &remote);

    assert!(laptop.copies().is_empty(), "{:?}", laptop.copies());
    assert_eq!(laptop.read(NOTE).as_deref(), Some(WITH_ROWS));
    assert_eq!(remote.text(NOTE).as_deref(), Some(WITH_ROWS));
}

#[test]
fn without_records_a_newer_local_version_is_sent_without_a_copy() {
    let (remote, laptop, _phone) = shared(EVERYTHING, TABLE);
    laptop.save(NOTE, WITH_ROWS);

    after_lost_records(&laptop, &remote);

    assert!(laptop.copies().is_empty(), "{:?}", laptop.copies());
    assert_eq!(remote.text(NOTE).as_deref(), Some(WITH_ROWS));
}

#[test]
fn without_records_edits_of_different_lines_merge() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    phone.save(NOTE, "один\nдва\nтри!\n");
    phone.sync(&remote);
    laptop.save(NOTE, "ОДИН\nдва\nтри\n");

    after_lost_records(&laptop, &remote);

    assert!(laptop.copies().is_empty(), "{:?}", laptop.copies());
    assert_eq!(laptop.read(NOTE).as_deref(), Some("ОДИН\nдва\nтри!\n"));
    assert_eq!(remote.text(NOTE).as_deref(), Some("ОДИН\nдва\nтри!\n"));
}

#[test]
fn without_records_a_clash_in_one_line_leaves_only_that_line_in_an_explained_copy() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    phone.save(NOTE, "один\nдва с телефона\nтри\n");
    phone.sync(&remote);
    laptop.save(NOTE, "один\nдва с ноутбука\nтри\n");

    after_lost_records(&laptop, &remote);

    assert_eq!(laptop.read(NOTE).as_deref(), Some("один\nдва с телефона\nтри\n"));
    let copies = laptop.copies();
    assert_eq!(copies.len(), 1, "{copies:?}");
    let copy = laptop.read(&copies[0]).unwrap();
    assert!(copy.contains("причина:") && copy.trim_end().ends_with("два с ноутбука"), "{copy}");
}

#[test]
fn without_synced_history_both_versions_survive_and_the_copy_explains_why() {
    let (remote, laptop, phone) = shared(NOTES_ONLY, TABLE);
    phone.save(NOTE, WITH_ROWS);
    phone.sync(&remote);

    after_lost_records(&laptop, &remote);

    assert_eq!(laptop.read(NOTE).as_deref(), Some(TABLE));
    let copies = laptop.copies();
    assert_eq!(copies.len(), 1, "{copies:?}");
    let copy = laptop.read(&copies[0]).unwrap();
    assert!(copy.contains("причина:") && copy.ends_with(WITH_ROWS), "{copy}");
}

#[test]
fn a_cloud_that_keeps_no_old_revisions_still_merges_both_edits() {
    let (remote, laptop, phone) = shared(NOTES_ONLY, LINES);
    remote.latest_only();
    phone.save(NOTE, "ОДИН\nдва\nтри\n");
    phone.sync(&remote);
    laptop.save(NOTE, "один\nдва\nТРИ\n");

    let outcome = laptop.sync(&remote);

    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed.iter().map(|(path, error)| format!("{path}: {error}")).collect::<Vec<_>>());
    assert!(laptop.copies().is_empty(), "{:?}", laptop.copies());
    assert_eq!(remote.text(NOTE).as_deref(), Some("ОДИН\nдва\nТРИ\n"));
}

#[test]
fn a_resolved_conflict_settles_and_nothing_travels_back_and_forth() {
    let (remote, laptop, phone) = shared(EVERYTHING, TABLE);
    phone.save(NOTE, WITH_ROWS);
    phone.sync(&remote);
    let uploads = remote.uploads();

    let fresh = after_lost_records(&laptop, &remote);

    assert_eq!(remote.uploads(), uploads, "версия из облака не уходит обратно в облако");
    assert_eq!(laptop.sync_on(&remote, &fresh).progress.total, 0);
    assert_eq!(phone.sync(&remote).progress.total, 0);
    assert_eq!(phone.read(NOTE).as_deref(), Some(WITH_ROWS));
}

#[test]
fn a_note_deep_in_folders_finds_its_own_history() {
    let (remote, laptop, phone) = devices(EVERYTHING);
    let note = "Папка/Подпапка/Тест.md";
    std::fs::create_dir_all(laptop.root.join("Папка/Подпапка")).unwrap();
    laptop.save(note, TABLE);
    laptop.sync(&remote);
    phone.sync(&remote);
    phone.save(note, WITH_ROWS);
    phone.sync(&remote);

    after_lost_records(&laptop, &remote);

    assert!(laptop.copies().is_empty(), "{:?}", laptop.copies());
    assert_eq!(laptop.read(note).as_deref(), Some(WITH_ROWS));
}

#[test]
fn every_conflict_copy_is_written_to_the_log_with_its_reason() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    phone.save(NOTE, "один\nдва с телефона\nтри\n");
    phone.sync(&remote);
    laptop.save(NOTE, "один\nдва с ноутбука\nтри\n");

    after_lost_records(&laptop, &remote);

    let log = std::fs::read_to_string(laptop.log()).unwrap();
    let copy = &laptop.copies()[0];
    assert!(log.contains(&format!("синхронизация: {NOTE}: правки с двух сторон задели одни и те же строки")) && log.contains(copy.as_str()), "{log}");
}

#[test]
fn a_note_edited_outside_the_app_is_not_guessed_and_both_texts_survive() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    phone.save(NOTE, "один\nдва\nтри с телефона\n");
    phone.sync(&remote);
    laptop.write(NOTE, "один снаружи\nдва\nтри\n");

    after_lost_records(&laptop, &remote);

    assert_eq!(laptop.read(NOTE).as_deref(), Some("один снаружи\nдва\nтри\n"));
    let copies = laptop.copies();
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert!(laptop.read(&copies[0]).unwrap().ends_with("один\nдва\nтри с телефона\n"));
}

#[test]
fn an_edit_session_that_kept_growing_after_a_sync_merges_from_the_synced_text() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    laptop.save(NOTE, "один\nдва\nтри\nчетыре\n");
    laptop.sync(&remote);
    phone.sync(&remote);
    laptop.save(NOTE, "один\nдва\nтри\nчетыре\nпять\n");
    phone.save(NOTE, "ОДИН\nдва\nтри\nчетыре\n");
    phone.sync(&remote);

    let outcome = laptop.sync(&remote);

    assert!(outcome.failed.is_empty() && laptop.copies().is_empty(), "{:?}", laptop.copies());
    assert_eq!(remote.text(NOTE).as_deref(), Some("ОДИН\nдва\nтри\nчетыре\nпять\n"));
}

#[test]
fn without_records_a_history_rewritten_after_sync_is_not_trusted_and_nothing_is_lost() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    laptop.save(NOTE, "один\nдва\nтри\nчетыре\n");
    laptop.sync(&remote);
    phone.sync(&remote);
    laptop.save(NOTE, "один\nдва\nтри\nчетыре\nпять\n");
    phone.save(NOTE, "ОДИН\nдва\nтри\nчетыре\n");
    phone.sync(&remote);

    after_lost_records(&laptop, &remote);

    let kept = format!("{}\n{}", laptop.read(NOTE).unwrap(), laptop.copies().iter().map(|copy| laptop.read(copy).unwrap()).collect::<String>());
    assert!(kept.contains("пять") && kept.contains("ОДИН"), "{kept}");
}

#[test]
fn records_from_before_the_upgrade_merge_through_history() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    let record = laptop.records.get(NOTE).unwrap().unwrap();
    laptop.records.put(&record, None).unwrap();
    phone.save(NOTE, "один\nдва\nтри!\n");
    phone.sync(&remote);
    laptop.save(NOTE, "ОДИН\nдва\nтри\n");

    laptop.sync(&remote);

    assert!(laptop.copies().is_empty(), "{:?}", laptop.copies());
    assert_eq!(remote.text(NOTE).as_deref(), Some("ОДИН\nдва\nтри!\n"));
}

#[test]
fn every_way_a_note_gets_synced_keeps_its_text_as_the_next_base() {
    let (remote, laptop, phone) = devices(EVERYTHING);
    laptop.save("Отправлена.md", "отправлена\n");
    remote.put("Пришла.md", "пришла\n");
    remote.put("Совпала.md", "одинаково\n");
    laptop.write("Совпала.md", "одинаково\n");
    laptop.write("Картинка.png", "не текст");

    laptop.sync(&remote);
    phone.sync(&remote);

    for (path, text) in [("Отправлена.md", "отправлена\n"), ("Пришла.md", "пришла\n"), ("Совпала.md", "одинаково\n")] {
        assert_eq!(laptop.records.base(path).unwrap().as_deref(), Some(text), "{path}");
    }
    assert_eq!(laptop.records.base("Картинка.png").unwrap(), None);
    let history = phone.files_under(".aquilum/history");
    assert!(!history.is_empty() && history.iter().all(|path| phone.records.base(path).unwrap().is_none()), "{history:?}");
}

#[test]
fn a_large_note_changed_on_both_sides_keeps_both_untouched() {
    let large = "строка\n".repeat(90_000);
    let (remote, laptop, phone) = shared(NOTES_ONLY, &large);
    phone.save(NOTE, &format!("{large}с телефона\n"));
    phone.sync(&remote);
    laptop.save(NOTE, &format!("{large}с ноутбука\n"));

    laptop.sync(&remote);

    assert_eq!(laptop.read(NOTE), Some(format!("{large}с ноутбука\n")));
    let copies = laptop.copies();
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(laptop.read(&copies[0]), Some(format!("{large}с телефона\n")));
}

fn old_records(path: &std::path::Path) {
    crate::sqlite::open(path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE records (key TEXT PRIMARY KEY, path TEXT NOT NULL, hash TEXT NOT NULL, size INTEGER NOT NULL, modified INTEGER NOT NULL,
             remote_id TEXT NOT NULL, remote_rev TEXT NOT NULL, checksum TEXT NOT NULL, remote_size INTEGER NOT NULL, remote_modified INTEGER NOT NULL) WITHOUT ROWID;
             INSERT INTO records VALUES ('тест.md', 'Тест.md', 'h', 1, 2, 'id', 'r1', 'c', 3, 4);
             PRAGMA user_version = 2;",
        )
        .unwrap();
}

#[test]
fn an_old_records_file_opens_and_gains_room_for_base_texts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("records.sqlite3");
    old_records(&path);

    let records = Records::open(&path).unwrap();

    let record = records.get(NOTE).unwrap().unwrap();
    assert_eq!((record.hash.as_str(), record.remote.rev.as_str(), records.base(NOTE).unwrap()), ("h", "r1", None));
    records.put(&record, Some("текст")).unwrap();
    assert_eq!(Records::open(&path).unwrap().base(NOTE).unwrap().as_deref(), Some("текст"));
}

#[test]
fn an_upload_records_the_hash_and_text_of_exactly_what_it_sent() {
    let (remote, device) = (FakeRemote::default(), Device::new());
    device.write(NOTE, "сохранено после проверки\n");
    let local = crate::sync::scan::LocalFile { path: NOTE.to_owned(), size: 1, modified: 1 };
    let facts = crate::sync::cycle::Facts { path: NOTE, local: Some(&local), hash: Some("хеш текста на момент проверки".to_owned()), remote: None, record: None };
    let staging = device.staging();
    let net = crate::sync::transfer::Net { root: &device.root, remote: &remote, staging: &staging, watch: &device.probe };

    let sent = crate::sync::apply::upload(&net, &facts).unwrap();

    assert_eq!(sent.hash, crate::files::document::hash_bytes("сохранено после проверки\n".as_bytes()));
    assert_eq!(sent.base.as_deref(), Some("сохранено после проверки\n"));
    assert_eq!(remote.text(NOTE).as_deref(), Some("сохранено после проверки\n"));
}

#[test]
fn an_old_records_file_opened_by_several_threads_at_once_is_upgraded_once() {
    for _ in 0..100 {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("records.sqlite3");
        old_records(&path);
        let start = std::sync::Barrier::new(6);

        let failed: Vec<String> = std::thread::scope(|scope| {
            let opening: Vec<_> = (0..6).map(|_| scope.spawn(|| {
                start.wait();
                Records::open(&path).err().map(|error| error.to_string())
            })).collect();
            opening.into_iter().filter_map(|opened| opened.join().unwrap()).collect()
        });

        assert!(failed.is_empty(), "{failed:?}");
        assert_eq!(Records::open(&path).unwrap().get(NOTE).unwrap().unwrap().remote.rev, "r1");
    }
}

#[test]
fn an_edit_made_right_after_the_texts_were_found_equal_is_still_sent() {
    let (remote, laptop, _) = devices(EVERYTHING);
    remote.put(NOTE, LINES);
    laptop.write(NOTE, LINES);
    let file = laptop.root.join(NOTE);
    remote.once_after("checksum", move || std::fs::write(file, "один\nдва\nтри\nчетыре\n").unwrap());

    laptop.sync(&remote);
    laptop.sync(&remote);

    assert_eq!(remote.text(NOTE).as_deref(), Some("один\nдва\nтри\nчетыре\n"));
}

#[test]
fn an_edit_made_while_the_cloud_version_downloads_joins_the_merge() {
    let (remote, laptop, phone) = shared(EVERYTHING, LINES);
    phone.save(NOTE, "один\nдва\nтри!\n");
    phone.sync(&remote);
    laptop.save(NOTE, "ОДИН\nдва\nтри\n");
    let file = laptop.root.join(NOTE);
    remote.once_after(&format!("download {NOTE}"), move || std::fs::write(file, "ОДИН\nДВА\nтри\n").unwrap());

    let outcome = laptop.sync(&remote);

    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed.iter().map(|(path, error)| format!("{path}: {error}")).collect::<Vec<_>>());
    assert_eq!(remote.text(NOTE).as_deref(), Some("ОДИН\nДВА\nтри!\n"));
    assert!(laptop.copies().is_empty(), "{:?}", laptop.copies());
}
