use super::device::{Device, NOTES_ONLY};
use super::scenes::{calm, device, scenes, settle, shared};
use super::lab::Lab;
use crate::sync::{Records, Remote};

const NOTE: &str = "Заметка.md";
const OTHER: &str = "Вторая.md";
const TRASHED: &str = ".trash/Заметка.md";

scenes!(
    a_trashed_note_lands_once_in_every_trash,
    a_restored_note_returns_everywhere_and_leaves_every_trash,
    an_emptied_trash_empties_every_trash_and_brings_nothing_back,
    a_restore_survives_the_other_device_emptying_the_trash,
    an_edit_outlives_the_trashing_on_another_device,
    the_same_note_trashed_on_both_devices_is_one_entry,
    a_note_trashed_recreated_and_trashed_again_keeps_both_texts,
    a_trashed_folder_returns_whole,
    lost_records_neither_bring_trash_back_nor_empty_it_elsewhere,
    a_device_that_does_not_sync_trash_takes_nothing_from_the_others,
);

fn trashed(cloud: &dyn Remote, notes: &[(&str, &str)]) -> (Device, Device) {
    let (laptop, phone) = shared(cloud, notes);
    notes.iter().for_each(|(path, _)| laptop.trash(path));
    settle(cloud, &[&laptop, &phone]);
    (laptop, phone)
}

pub fn a_trashed_note_lands_once_in_every_trash(cloud: &dyn Lab) {
    let (_laptop, phone) = trashed(cloud, &[(NOTE, "текст")]);

    assert_eq!((phone.files(), phone.trash_notes()), (Vec::new(), vec![TRASHED.to_owned()]));
    assert_eq!(phone.read(TRASHED).as_deref(), Some("текст"));
}

pub fn a_restored_note_returns_everywhere_and_leaves_every_trash(cloud: &dyn Lab) {
    let (laptop, phone) = trashed(cloud, &[(NOTE, "текст")]);

    phone.restore(TRASHED);
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((laptop.read(NOTE).as_deref(), laptop.files_under(".trash").len()), (Some("текст"), 0));
}

pub fn an_emptied_trash_empties_every_trash_and_brings_nothing_back(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "текст"), (OTHER, "второй")]);
    laptop.trash(NOTE);
    settle(cloud, &[&laptop, &phone]);

    phone.empty_trash();
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((laptop.files(), laptop.files_under(".trash").len()), (vec![OTHER.to_owned()], 0));
}

pub fn a_restore_survives_the_other_device_emptying_the_trash(cloud: &dyn Lab) {
    let (laptop, phone) = trashed(cloud, &[(NOTE, "текст"), (OTHER, "второй")]);

    laptop.empty_trash();
    phone.restore(TRASHED);
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((laptop.read(NOTE).as_deref(), laptop.files(), laptop.files_under(".trash").len()), (Some("текст"), vec![NOTE.to_owned()], 0));
}

pub fn an_edit_outlives_the_trashing_on_another_device(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "один\nдва\n")]);

    laptop.trash(NOTE);
    phone.save(NOTE, "один\nдва\nтри\n");
    settle(cloud, &[&laptop, &phone]);

    assert_eq!(laptop.read(NOTE).as_deref(), Some("один\nдва\nтри\n"));
    assert_eq!(phone.read(TRASHED).as_deref(), Some("один\nдва\n"));
}

pub fn the_same_note_trashed_on_both_devices_is_one_entry(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "текст")]);

    laptop.trash(NOTE);
    phone.trash(NOTE);
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((laptop.files(), laptop.trash_notes()), (Vec::new(), vec![TRASHED.to_owned()]));
}

pub fn a_note_trashed_recreated_and_trashed_again_keeps_both_texts(cloud: &dyn Lab) {
    let (laptop, phone) = trashed(cloud, &[(NOTE, "первый")]);

    phone.save(NOTE, "второй");
    settle(cloud, &[&laptop, &phone]);
    phone.trash(NOTE);
    settle(cloud, &[&laptop, &phone]);

    let mut texts: Vec<_> = laptop.trash_notes().iter().filter_map(|path| laptop.read(path)).collect();
    texts.sort();
    assert_eq!((laptop.files(), texts), (Vec::new(), vec!["второй".to_owned(), "первый".to_owned()]));
}

pub fn a_trashed_folder_returns_whole(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[("Папка/Первая.md", "один"), ("Папка/Глубже/Вторая.md", "два")]);
    laptop.trash("Папка");
    settle(cloud, &[&laptop, &phone]);
    assert_eq!((phone.files(), phone.trash_notes().len()), (Vec::new(), 2));

    phone.restore(".trash/Папка");
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((laptop.files(), laptop.files_under(".trash").len()), (vec!["Папка/Глубже/Вторая.md".to_owned(), "Папка/Первая.md".to_owned()], 0));
}

pub fn lost_records_neither_bring_trash_back_nor_empty_it_elsewhere(cloud: &dyn Lab) {
    let (laptop, phone) = trashed(cloud, &[(NOTE, "текст")]);
    let fresh = Records::memory().unwrap();

    assert!(laptop.sync_on(cloud, &fresh).failed.is_empty());
    settle(cloud, &[&phone]);
    assert!(laptop.sync_on(cloud, &fresh).failed.is_empty());

    assert_eq!(laptop.state(), phone.state());
    assert_eq!((phone.files(), phone.trash_notes()), (Vec::new(), vec![TRASHED.to_owned()]));
}

pub fn a_device_that_does_not_sync_trash_takes_nothing_from_the_others(cloud: &dyn Lab) {
    let (laptop, tablet) = trashed(cloud, &[(NOTE, "текст")]);
    let phone = Device::with(NOTES_ONLY);
    phone.write(".trash/Своё.md", "только здесь");

    calm(cloud, &[&phone, &laptop, &tablet, &phone]);
    let newcomer = device();
    settle(cloud, &[&laptop, &tablet, &newcomer]);

    assert_eq!(phone.files_under(".trash"), [".trash/Своё.md"]);
    assert_eq!(newcomer.trash_notes(), [TRASHED]);
}
