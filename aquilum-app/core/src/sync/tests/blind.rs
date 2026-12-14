use super::device::Device;
use super::fake::FakeRemote;
use std::sync::Arc;

const PICTURE: &str = "Снимок.bin";

#[test]
fn equal_files_meet_without_a_copy_or_an_upload() {
    let remote = FakeRemote::blind();
    let device = Device::new();
    for (path, text) in [("Общая.md", "одинаково"), (PICTURE, "\u{0}\u{1}\u{2}")] {
        remote.put(path, text);
        device.write(path, text);
    }

    assert!(device.sync(&remote).failed.is_empty());

    assert_eq!((remote.uploads(), device.files()), (0, vec!["Общая.md".to_owned(), PICTURE.to_owned()]));
    assert_eq!(device.sync(&remote).progress.total, 0);
}

#[test]
fn different_files_of_the_same_size_are_not_taken_for_equal() {
    let remote = FakeRemote::blind();
    remote.put(PICTURE, "облако");
    let device = Device::new();
    device.write(PICTURE, "ноутбк");

    assert!(device.sync(&remote).failed.is_empty());

    assert_eq!(remote.text(PICTURE).as_deref(), Some("ноутбк"));
    let copies: Vec<String> = device.copies().iter().map(|copy| device.read(copy).unwrap()).collect();
    assert_eq!(copies, ["облако"]);
}

#[test]
fn an_upload_the_cloud_refused_is_not_taken_for_sent() {
    let remote = Arc::new(FakeRemote::blind());
    let device = Device::new();
    device.write(PICTURE, "моё");
    let other = Arc::clone(&remote);
    remote.once_after(&format!("upload {PICTURE}"), move || other.put(PICTURE, "чужое"));

    let refused = device.sync(&*remote);

    assert_eq!(refused.failed.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), [PICTURE]);
    assert_eq!(remote.text(PICTURE).as_deref(), Some("чужое"));
    assert!(device.sync(&*remote).failed.is_empty());
    let kept = device.kept_text();
    assert!(kept.contains("моё") && kept.contains("чужое"), "{kept}");
}

#[test]
fn the_same_file_sent_meanwhile_settles_on_the_next_pass_without_a_copy() {
    let remote = Arc::new(FakeRemote::blind());
    let device = Device::new();
    device.write(PICTURE, "одно и то же");
    let other = Arc::clone(&remote);
    remote.once_after(&format!("upload {PICTURE}"), move || other.put(PICTURE, "одно и то же"));

    device.sync(&*remote);
    let settled = device.sync(&*remote);

    assert!(settled.failed.is_empty(), "{:?}", settled.failed);
    assert!(device.copies().is_empty(), "{:?}", device.copies());
    assert_eq!(device.sync(&*remote).progress.total, 0);
}
