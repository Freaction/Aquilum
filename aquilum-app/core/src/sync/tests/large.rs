use super::device::{Device, EVERYTHING, LIMIT, LIMITED};
use super::fake::FakeRemote;
use crate::settings::models::SyncSettings;
use crate::sync::Large;

fn large_text() -> String {
    "в".repeat(LIMIT as usize / 2 + 1)
}

fn listed(device: &Device) -> Vec<Large> {
    device.probe.measured.lock().unwrap().0.clone()
}

fn large(path: &str, size: u64, kept: bool) -> Large {
    Large { path: path.to_owned(), size, kept }
}

#[test]
fn a_large_file_stays_on_the_device_and_is_listed() {
    let remote = FakeRemote::default();
    let device = Device::with(LIMITED);
    device.write("Видео/Лекция.mp4", &large_text());
    device.write("Заметка.md", "текст");

    device.sync(&remote);

    assert_eq!(remote.paths(), vec!["Заметка.md".to_owned()]);
    assert_eq!(listed(&device), vec![large("Видео/Лекция.mp4", LIMIT + 2, true)]);
}

#[test]
fn a_synced_file_that_grows_large_is_deleted_nowhere() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(LIMITED), Device::with(LIMITED));
    laptop.write("Схема.pdf", "маленькая");
    laptop.sync(&remote);
    phone.sync(&remote);

    laptop.write("Схема.pdf", &large_text());
    laptop.sync(&remote);
    phone.sync(&remote);

    assert_eq!(remote.text("Схема.pdf").as_deref(), Some("маленькая"));
    assert_eq!(phone.read("Схема.pdf").as_deref(), Some("маленькая"));
    assert!(!phone.trashed());
}

#[test]
fn a_large_file_already_in_the_cloud_is_downloaded_and_listed_as_in_the_cloud() {
    let remote = FakeRemote::default();
    remote.put("Архив.zip", &large_text());
    let device = Device::with(LIMITED);

    device.sync(&remote);
    device.sync(&remote);

    assert_eq!(device.read("Архив.zip"), Some(large_text()));
    assert_eq!(listed(&device), vec![large("Архив.zip", LIMIT + 2, false)]);
}

#[test]
fn a_large_file_sent_by_hand_reaches_other_devices_and_keeps_syncing() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(LIMITED), Device::with(LIMITED));
    laptop.write("Лекция.mp4", &large_text());
    laptop.sync(&remote);
    assert!(remote.text("Лекция.mp4").is_none());

    laptop.allowed.borrow_mut().push("Лекция.mp4".to_owned());
    laptop.sync(&remote);
    phone.sync(&remote);
    laptop.allowed.borrow_mut().clear();
    laptop.write("Лекция.mp4", &(large_text() + "!"));
    laptop.sync(&remote);
    phone.sync(&remote);

    assert_eq!(phone.read("Лекция.mp4"), Some(large_text() + "!"));
    assert_eq!(listed(&laptop), vec![large("Лекция.mp4", LIMIT + 3, false)]);
}

#[test]
fn the_cloud_share_leaves_large_files_out() {
    let remote = FakeRemote::default();
    let device = Device::with(LIMITED);
    device.write("Видео.mp4", &large_text());
    device.write("Заметка.md", "текст");

    device.sync(&remote);

    let size = device.probe.measured.lock().unwrap().1;
    assert_eq!((size.synced, size.files), (10, 1));
}

#[test]
fn history_and_trash_out_of_scope_stay_out_of_the_size_and_the_list() {
    let remote = FakeRemote::default();
    let device = Device::with(LIMITED);
    device.write(".aquilum/history/Папка/Лекция.md/1", &large_text());
    device.write(".trash/.aquilum/history/Старое.md/1", &large_text());
    device.write(".trash/Старое.mp4", "маленькое");
    device.write("Заметка.md", "текст");

    device.sync(&remote);

    assert_eq!(device.probe.measured.lock().unwrap().1.synced, 10);
    assert!(listed(&device).is_empty());
}

#[test]
fn large_history_and_trash_stay_on_the_device_when_they_are_synced() {
    let remote = FakeRemote::default();
    let device = Device::with(SyncSettings { limit: true, limit_mb: 1, ..EVERYTHING });
    device.write(".aquilum/history/Лекция.md/1", &large_text());
    device.write(".aquilum/history/Лекция.md/2", "маленькая");
    device.write(".trash/Старое.mp4", &large_text());

    device.sync(&remote);

    assert_eq!(remote.paths(), vec![".aquilum/history/Лекция.md/2".to_owned()]);
    assert!(listed(&device).is_empty());
}

#[test]
fn without_a_limit_every_file_goes_to_the_cloud() {
    let remote = FakeRemote::default();
    let device = Device::new();
    device.write("Видео/Лекция.mp4", &large_text());
    device.write("Заметка.md", "текст");

    device.sync(&remote);

    assert_eq!(remote.paths(), vec!["Видео/Лекция.mp4".to_owned(), "Заметка.md".to_owned()]);
    assert!(listed(&device).is_empty());
}

#[test]
fn the_limit_set_in_the_settings_decides_what_stays_on_the_device() {
    let remote = FakeRemote::default();
    let device = Device::with(SyncSettings { limit: true, limit_mb: 2, ..EVERYTHING });
    device.write("Меньше.mp4", &"в".repeat(LIMIT as usize * 3 / 4));
    device.write("Больше.mp4", &"в".repeat(LIMIT as usize * 5 / 4));

    device.sync(&remote);

    assert_eq!(remote.paths(), vec!["Меньше.mp4".to_owned()]);
    assert_eq!(listed(&device), vec![large("Больше.mp4", LIMIT * 5 / 2, true)]);
}
