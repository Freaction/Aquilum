use super::device::Device;
use super::fake::FakeRemote;
use super::lab::{Fault, Lab, Op};
use crate::sync::{Deletions, SyncError};

fn synced(count: usize) -> (FakeRemote, Device) {
    let (remote, device) = (FakeRemote::default(), Device::new());
    (0..count).for_each(|index| device.write(&format!("Папка/Заметка {index}.md"), &format!("текст {index}")));
    device.write("Корень.md", "корень");
    device.sync(&remote);
    (remote, device)
}

fn guarded(device: &Device, remote: &FakeRemote) -> bool {
    matches!(device.try_sync(remote), Err(SyncError::Deletions { .. }))
}

fn whole(device: &Device, count: usize) -> bool {
    (0..count).all(|index| device.read(&format!("Папка/Заметка {index}.md")) == Some(format!("текст {index}")))
}

#[test]
fn files_deleted_on_the_device_come_back_from_the_cloud() {
    let (remote, device) = synced(12);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();
    assert!(guarded(&device, &remote));

    device.deletions.set(Deletions::Restore);
    let outcome = device.sync(&remote);

    assert!(outcome.failed.is_empty());
    assert!(whole(&device, 12));
    assert_eq!(remote.paths().len(), 13);
    assert!(!device.trashed());
}

#[test]
fn files_deleted_in_the_cloud_are_sent_back_from_the_device() {
    let (remote, device) = synced(12);
    remote.remove_folder("Папка");
    assert!(matches!(device.try_sync(&remote), Err(SyncError::Deletions { planned: 12, here: 0, synced: 13 })), "пропали в облаке, а не здесь");

    device.deletions.set(Deletions::Restore);
    device.sync(&remote);

    assert_eq!(remote.paths().len(), 13);
    assert!(whole(&device, 12));
}

#[test]
fn a_restore_cut_short_never_turns_into_deletions_later() {
    let (remote, device) = synced(12);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();
    assert!(guarded(&device, &remote));
    (0..8).for_each(|index| remote.fail(Op::Download, &format!("Папка/Заметка {index}.md"), Fault::Refused));

    device.deletions.set(Deletions::Restore);
    assert_eq!(device.sync(&remote).failed.len(), 8);
    remote.heal();
    let next = device.sync(&remote);

    assert!(next.failed.is_empty());
    assert!(whole(&device, 12));
    assert_eq!(remote.paths().len(), 13);
}

#[test]
fn an_offline_restore_keeps_everything_in_the_cloud() {
    let (remote, device) = synced(12);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();
    remote.fail(Op::Download, "", Fault::Offline);

    device.deletions.set(Deletions::Restore);
    let _ = device.try_sync(&remote);
    remote.heal();
    device.sync(&remote);

    assert!(whole(&device, 12));
    assert_eq!(remote.paths().len(), 13);
}

#[test]
fn a_restore_lasts_one_pass_and_later_deletions_go_as_usual() {
    let (remote, device) = synced(12);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();
    device.deletions.set(Deletions::Restore);
    device.sync(&remote);
    device.deletions.set(Deletions::Guard);

    device.delete("Корень.md");
    device.sync(&remote);

    assert_eq!(remote.paths().len(), 12);
    assert!(device.read("Корень.md").is_none());
}

#[test]
fn edits_made_meanwhile_are_kept_on_both_sides() {
    let (remote, device) = synced(12);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();
    device.write("Корень.md", "правка");
    device.write("Новая.md", "новая");

    device.deletions.set(Deletions::Restore);
    device.sync(&remote);

    assert_eq!((remote.text("Корень.md"), remote.text("Новая.md")), (Some("правка".to_owned()), Some("новая".to_owned())));
    assert!(whole(&device, 12));
}

#[test]
fn a_file_deleted_on_both_sides_stays_deleted() {
    let (remote, device) = synced(12);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();
    device.delete("Корень.md");
    let other = Device::new();
    other.sync(&remote);
    other.delete("Корень.md");
    other.sync(&remote);

    device.deletions.set(Deletions::Restore);
    device.sync(&remote);

    assert!(device.read("Корень.md").is_none() && remote.text("Корень.md").is_none());
    assert!(whole(&device, 12));
}

#[test]
fn a_backup_cloud_never_downloads_when_asked_to_restore() {
    let (remote, device) = synced(12);
    device.backup.set(true);
    std::fs::remove_dir_all(device.root.join("Папка")).unwrap();

    device.deletions.set(Deletions::Restore);
    let _ = device.try_sync(&remote);

    assert!(device.files_under("Папка").is_empty());
    assert_eq!(remote.paths().len(), 13);
}
