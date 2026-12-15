use super::device::{Device, EVERYTHING};
use super::fake::FakeRemote;
use crate::sync::transfer::TRANSFERS;
use std::time::Duration;

#[test]
fn a_folder_deleted_in_the_cloud_takes_its_notes_along() {
    let remote = FakeRemote::default();
    let device = Device::new();
    device.write("Папка/Первая.md", "один");
    device.write("Папка/Вложенная/Вторая.md", "два");
    device.write("Остаётся.md", "три");
    device.sync(&remote);

    remote.remove_folder("Папка");
    device.sync(&remote);

    assert_eq!(device.files(), vec!["Остаётся.md".to_owned()]);
    assert!(device.trashed());
}

#[test]
fn a_stopped_pass_starts_no_new_transfers_and_the_next_one_finishes() {
    let remote = FakeRemote::default();
    remote.slow_transfers(Duration::from_millis(20));
    let device = Device::new();
    for index in 0..20 {
        device.write(&format!("Заметка {index}.md"), "текст");
    }

    let stopped = device.sync_until(&remote, 1);

    assert!(stopped.stopped);
    assert!((1..=TRANSFERS).contains(&remote.paths().len()), "{}", remote.paths().len());
    assert_eq!(device.records.state("cursor").unwrap(), None);
    let finished = device.sync(&remote);
    assert!(!finished.stopped && finished.failed.is_empty());
    assert_eq!(remote.paths().len(), 20);
}

#[test]
fn deleting_most_files_waits_for_confirmation() {
    let remote = FakeRemote::default();
    let device = Device::new();
    for index in 0..10 {
        device.write(&format!("Заметка {index}.md"), "текст");
    }
    device.sync(&remote);
    for index in 0..6 {
        device.delete(&format!("Заметка {index}.md"));
    }

    assert!(matches!(device.try_sync(&remote), Err(crate::sync::SyncError::Deletions { planned: 6, here: 6, synced: 10 })));
    assert_eq!(remote.paths().len(), 10);
    device.deletions.set(crate::sync::Deletions::Allow);
    device.sync(&remote);

    assert_eq!(remote.paths().len(), 4);
}

#[test]
fn a_vanished_cloud_folder_is_filled_again_and_nothing_here_is_deleted() {
    let remote = FakeRemote::default();
    let device = Device::new();
    for index in 0..3 {
        device.write(&format!("Заметка {index}.md"), "текст");
    }
    device.sync(&remote);
    remote.wipe_and_expire();

    let outcome = device.sync(&remote);

    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed.iter().map(|(path, error)| format!("{path}: {error}")).collect::<Vec<_>>());
    assert_eq!(remote.paths().len(), 3);
    assert_eq!(device.files().len(), 3);
    assert!(!device.trashed());
    assert!(std::fs::read_to_string(device.log()).unwrap().contains("папка в облаке пропала"));
}

#[test]
fn an_emptied_vault_folder_deletes_nothing_in_the_cloud() {
    let remote = FakeRemote::default();
    let device = Device::new();
    for index in 0..10 {
        device.write(&format!("Папка/Заметка {index}.md"), "текст");
    }
    device.sync(&remote);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();

    assert!(device.try_sync(&remote).is_err());

    assert_eq!(remote.paths().len(), 10);
}

#[test]
fn the_last_pass_is_remembered_across_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("records.sqlite3");
    let memory = crate::sync::Memory {
        done: Some(1),
        large: vec![crate::sync::Large { path: "Видео.mp4".to_owned(), size: 20, kept: true }],
        size: crate::sync::Size { synced: 10, files: 1 },
        allowed: Vec::new(),
    };
    crate::sync::Records::open(&path).unwrap().remember(&memory).unwrap();

    let recalled = crate::sync::Records::open(&path).unwrap().recall();

    assert_eq!((recalled.done, recalled.large, recalled.size), (memory.done, memory.large, memory.size));
}

fn with_notes_and_trash(notes: usize, trashed: usize) -> (FakeRemote, Device) {
    let (remote, device) = (FakeRemote::default(), Device::with(EVERYTHING));
    (0..notes).for_each(|index| device.write(&format!("Заметка {index}.md"), "текст"));
    (0..trashed).for_each(|index| device.write(&format!(".trash/Удалённая {index}.md"), "текст"));
    device.sync(&remote);
    (remote, device)
}

#[test]
fn emptying_a_large_trash_needs_no_confirmation() {
    let (remote, device) = with_notes_and_trash(3, 12);

    device.empty_trash();
    device.sync(&remote);

    assert_eq!(remote.paths().len(), 3);
}

#[test]
fn a_large_trash_does_not_hide_the_deletion_of_most_notes() {
    let (remote, device) = with_notes_and_trash(10, 30);
    (0..6).for_each(|index| device.delete(&format!("Заметка {index}.md")));

    assert!(matches!(device.try_sync(&remote), Err(crate::sync::SyncError::Deletions { planned: 6, here: 6, synced: 10 })));
    assert_eq!(remote.paths().len(), 40);
}

#[test]
fn the_last_note_deleted_on_one_device_does_not_come_back_from_another() {
    let remote = FakeRemote::listed();
    let (laptop, phone) = (Device::new(), Device::new());
    laptop.write("Заметка.md", "текст");
    laptop.sync(&remote);
    phone.sync(&remote);

    laptop.delete("Заметка.md");
    laptop.sync(&remote);
    phone.sync(&remote);
    laptop.sync(&remote);

    assert_eq!((remote.paths(), phone.files(), laptop.files()), (Vec::<String>::new(), Vec::new(), Vec::new()));
    assert!(phone.trashed());
}
