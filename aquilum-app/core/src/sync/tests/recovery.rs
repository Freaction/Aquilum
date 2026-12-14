use super::lab::{Fault, Lab, Op};
use super::device::{Device, EVERYTHING};
use super::fake::FakeRemote;
use crate::sync::Outcome;
use std::sync::Arc;

const TRASHED: &str = ".trash/Заметка.md";

fn two_synced(text: &str) -> (FakeRemote, Device, Device) {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::new(), Device::new());
    laptop.write("Заметка.md", text);
    laptop.sync(&remote);
    phone.sync(&remote);
    (remote, laptop, phone)
}

#[test]
fn an_edit_with_the_same_size_and_time_is_not_stuck_forever() {
    let (remote, laptop, phone) = two_synced("abc\n");
    let synced = laptop.modified("Заметка.md");
    laptop.write("Заметка.md", "abd\n");
    laptop.set_modified("Заметка.md", synced);

    phone.write("Заметка.md", "abc\nс телефона\n");
    phone.sync(&remote);
    laptop.sync(&remote);

    let last = laptop.sync(&remote);
    assert!(last.failed.is_empty(), "{:?}", last.failed);
    let text = laptop.read("Заметка.md").unwrap();
    assert!(text.contains("с телефона"));
    assert!(text.contains("abd") || laptop.copies().iter().any(|copy| laptop.read(copy).unwrap().contains("abd")));
}

#[test]
fn a_cloud_file_missing_from_the_changes_is_found_by_a_full_listing() {
    let remote = FakeRemote::default();
    let device = Device::new();
    device.write("Старая.md", "есть");
    device.sync(&remote);

    remote.put_quietly("Новая.md", "из облака");
    device.write("Новая.md", "с устройства");
    assert_eq!(device.sync(&remote).failed.len(), 1);
    let second = device.sync(&remote);

    assert!(second.failed.is_empty(), "{:?}", second.failed);
    assert_eq!(device.read("Новая.md").as_deref(), Some("с устройства"));
    let copies: Vec<String> = device.copies().iter().map(|copy| device.read(copy).unwrap()).collect();
    assert!(matches!(copies.as_slice(), [copy] if copy.contains("причина:") && copy.ends_with("
из облака
")), "{copies:?}");
}

#[test]
fn a_failed_upload_leaves_no_extra_conflict_copies() {
    let remote = FakeRemote::default();
    remote.put("Спор.md", "из облака");
    let device = Device::new();
    device.write("Спор.md", "с устройства");

    remote.fail(Op::Upload, "", Fault::Refused);
    device.sync(&remote);
    device.sync(&remote);
    assert!(device.copies().is_empty());
    remote.heal();
    device.sync(&remote);

    assert_eq!(device.copies().len(), 1);
}

#[test]
fn identical_edits_on_both_devices_make_no_copy() {
    let (remote, laptop, phone) = two_synced("один\nдва\nтри\n");

    laptop.write("Заметка.md", "один\nДВА\nтри\n");
    laptop.sync(&remote);
    phone.write("Заметка.md", "один\nДВА\nтри\nчетыре\n");
    phone.sync(&remote);

    assert_eq!(phone.read("Заметка.md").as_deref(), Some("один\nДВА\nтри\nчетыре\n"));
    assert!(phone.copies().is_empty());
}

#[test]
fn a_note_that_is_not_utf8_keeps_both_versions() {
    let (remote, laptop, phone) = two_synced("текст");

    laptop.write_bytes("Заметка.md", &[0xFF, 0xFE, 0x01]);
    laptop.sync(&remote);
    phone.write_bytes("Заметка.md", &[0xFF, 0xFE, 0x02, 0x03]);
    let before = remote.downloads().len();
    let outcome = phone.sync(&remote);

    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    assert_eq!(phone.copies().len(), 1);
    assert_eq!(remote.downloads()[before..], ["Заметка.md"], "версия из облака скачивается один раз");
}

#[test]
fn a_truncated_base_version_never_reaches_the_note() {
    let (remote, laptop, phone) = two_synced("один\nдва\nтри\n");
    laptop.write("Заметка.md", "ОДИН\nдва\nтри\n");
    laptop.sync(&remote);
    phone.write("Заметка.md", "один\nдва\nтри!\n");

    remote.short_downloads(true);
    assert!(!phone.sync(&remote).failed.is_empty());
    assert_eq!(phone.read("Заметка.md").as_deref(), Some("один\nдва\nтри!\n"));
    remote.short_downloads(false);
    phone.sync(&remote);

    assert_eq!(phone.read("Заметка.md").as_deref(), Some("ОДИН\nдва\nтри!\n"));
}

#[test]
fn a_download_left_by_a_crash_is_cleared_by_the_next_pass() {
    let remote = FakeRemote::default();
    let device = Device::new();
    std::fs::create_dir_all(device.staging()).unwrap();
    std::fs::write(device.staging().join("оборванная загрузка"), "часть файла").unwrap();

    device.sync(&remote);

    assert!(!device.staging().join("оборванная загрузка").exists());
}

fn sent_meanwhile(cloud: Option<&str>, mine: &str, other: &'static str) -> (Arc<FakeRemote>, Device, Outcome) {
    let remote = Arc::new(FakeRemote::default());
    let laptop = Device::with(EVERYTHING);
    if let Some(text) = cloud {
        laptop.write(TRASHED, text);
        laptop.sync(&*remote);
    }
    laptop.write(TRASHED, mine);
    laptop.write("Общая.md", "одинаковая");
    remote.put("Общая.md", "одинаковая");
    let phone = Arc::clone(&remote);
    remote.once_after("checksum", move || phone.put(TRASHED, other));
    let outcome = laptop.sync(&*remote);
    (remote, laptop, outcome)
}

#[test]
fn a_copy_the_other_device_sent_meanwhile_counts_as_sent() {
    let (remote, laptop, outcome) = sent_meanwhile(None, "удалённое", "удалённое");

    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    let uploads = remote.uploads();
    assert!(laptop.sync(&*remote).failed.is_empty());
    assert_eq!(remote.uploads(), uploads);
}

#[test]
fn the_same_edit_sent_meanwhile_counts_as_sent() {
    let (_, _, outcome) = sent_meanwhile(Some("было"), "стало у обоих", "стало у обоих");

    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
}

#[test]
fn a_different_copy_sent_meanwhile_is_not_overwritten() {
    let (remote, _, outcome) = sent_meanwhile(None, "моё", "чужое");

    assert_eq!(remote.text(TRASHED).as_deref(), Some("чужое"));
    assert_eq!(outcome.failed.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), [TRASHED]);
}
