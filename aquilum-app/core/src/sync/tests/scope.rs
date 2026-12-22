use super::device::{Device, EVERYTHING, NOTES_ONLY};
use super::fake::FakeRemote;
use crate::sync::Remote;
use crate::settings::models::SyncSettings;

const DELETED_AT: u64 = 1_767_225_600_000;
const VERSION: &str = ".aquilum/history/Идея.md/1000_aaaa_me.md";

#[test]
fn trash_and_history_travel_with_their_dates() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(EVERYTHING), Device::with(EVERYTHING));
    laptop.write(".trash/Старое.md", "удалённое");
    laptop.set_modified(".trash/Старое.md", DELETED_AT);
    laptop.write(VERSION, "версия");

    laptop.sync(&remote);
    phone.sync(&remote);

    assert_eq!(phone.read(".trash/Старое.md").as_deref(), Some("удалённое"));
    assert_eq!(phone.modified(".trash/Старое.md"), DELETED_AT);
    assert_eq!(phone.read(VERSION).as_deref(), Some("версия"));
}

#[test]
fn switched_off_trash_and_history_stay_on_the_device() {
    let remote = FakeRemote::default();
    let device = Device::with(NOTES_ONLY);
    device.write(".trash/Старое.md", "удалённое");
    device.write(VERSION, "версия");
    device.write("Идея.md", "текст");

    device.sync(&remote);

    assert_eq!(remote.paths(), vec!["Идея.md".to_owned()]);
}

#[test]
fn trash_without_history_leaves_out_the_history_of_trashed_notes() {
    let remote = FakeRemote::default();
    let device = Device::with(SyncSettings { history: false, ..EVERYTHING });
    device.write(".trash/Старое.md", "удалённое");
    device.write(".trash/.aquilum/history/Старое.md/1000_aaaa_me.md", "версия");

    device.sync(&remote);

    assert_eq!(remote.paths(), vec![".trash/Старое.md".to_owned()]);
}

#[test]
fn a_cleaned_trash_item_disappears_everywhere_without_a_second_trash() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(EVERYTHING), Device::with(EVERYTHING));
    laptop.write(".trash/Старое.md", "удалённое");
    laptop.sync(&remote);
    phone.sync(&remote);

    laptop.delete(".trash/Старое.md");
    laptop.sync(&remote);
    phone.sync(&remote);

    assert!(phone.read(".trash/Старое.md").is_none());
    assert!(!phone.root.join(".trash").join(".trash").exists());
    assert_eq!(remote.paths(), Vec::<String>::new());
}

#[test]
fn a_deleted_note_reaches_the_trash_of_every_device() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(EVERYTHING), Device::with(EVERYTHING));
    laptop.write("Заметка.md", "текст");
    laptop.sync(&remote);
    phone.sync(&remote);

    phone.delete("Заметка.md");
    phone.sync(&remote);
    laptop.sync(&remote);
    laptop.sync(&remote);
    phone.sync(&remote);

    assert!(laptop.read("Заметка.md").is_none());
    assert_eq!(phone.read(".trash/Заметка.md").as_deref(), Some("текст"));
}

#[test]
fn a_pulled_note_reuses_the_history_version_that_came_with_it() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(EVERYTHING), Device::with(EVERYTHING));
    laptop.keep_history();
    phone.keep_history();
    laptop.save("(Черновик).md", "первый текст");

    laptop.sync(&remote);
    phone.sync(&remote);
    phone.sync(&remote);
    laptop.sync(&remote);

    assert_eq!(phone.read("(Черновик).md").as_deref(), Some("первый текст"));
    assert_eq!((laptop.versions("(Черновик).md"), phone.versions("(Черновик).md")), (1, 1));
}

#[test]
fn turning_history_on_later_brings_what_the_cloud_already_has() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(EVERYTHING), Device::with(NOTES_ONLY));
    laptop.write(VERSION, "версия");
    laptop.sync(&remote);
    phone.sync(&remote);
    assert!(phone.read(VERSION).is_none());

    phone.scope.set(EVERYTHING);
    phone.sync(&remote);

    assert_eq!(phone.read(VERSION).as_deref(), Some("версия"));
}

#[test]
fn watched_positions_travel_even_with_trash_and_history_off() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(NOTES_ONLY), Device::with(NOTES_ONLY));
    laptop.write(".aquilum/progress/aaaa1111.json", "{}");
    laptop.write(".aquilum/progress/.aaaa1111.json.tmp", "{");
    laptop.write(".aquilum/progress/старое/bbbb2222.json", "{}");
    laptop.write(".aquilum/spelling/aaaa1111.json", "{}");
    laptop.write(".aquilum/spelling/ru_RU.dic", "1\nслово\n");

    laptop.sync(&remote);
    phone.sync(&remote);

    assert_eq!(remote.paths(), [".aquilum/progress/aaaa1111.json", ".aquilum/spelling/aaaa1111.json", ".aquilum/spelling/ru_RU.dic"]);
    assert_eq!(phone.read(".aquilum/spelling/ru_RU.dic").as_deref(), Some("1\nслово\n"));
    laptop.delete(".aquilum/spelling/ru_RU.dic");
    laptop.sync(&remote);
    phone.sync(&remote);
    assert!(phone.read(".aquilum/spelling/ru_RU.dic").is_none(), "удалённый словарь уходит со всех устройств");
    assert_eq!(phone.read(".aquilum/progress/aaaa1111.json").as_deref(), Some("{}"));
}

#[test]
fn a_device_synced_before_positions_travelled_lists_the_cloud_again() {
    let remote = FakeRemote::default();
    let (laptop, phone) = (Device::with(NOTES_ONLY), Device::with(NOTES_ONLY));
    laptop.write(".aquilum/progress/aaaa1111.json", "{}");
    laptop.sync(&remote);
    phone.records.commit(&remote.snapshot().unwrap().0, "trash=false;history=false;progress=true").unwrap();

    phone.sync(&remote);

    assert_eq!(phone.read(".aquilum/progress/aaaa1111.json").as_deref(), Some("{}"));
}

#[test]
fn service_folders_stay_on_their_device_and_dot_folders_sync() {
    let remote = FakeRemote::default();
    remote.put(".obsidian/app.json", "{}");
    remote.put(".архив/Старое.md", "из облака");
    let device = Device::new();
    device.write(".aquilum/заметка.md", "служебное");
    device.write(".DS_Store", "finder");
    device.write(".заметки/Идея.md", "с точкой");
    device.write("Видимая.md", "текст");

    device.sync(&remote);

    assert_eq!(remote.paths(), [".obsidian/app.json", ".архив/Старое.md", ".заметки/Идея.md", "Видимая.md"]);
    assert!(device.read(".obsidian/app.json").is_none());
    assert_eq!(device.read(".архив/Старое.md").as_deref(), Some("из облака"));
}
