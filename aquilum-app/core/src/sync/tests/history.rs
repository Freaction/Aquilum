use super::scenes::{scenes, settle, shared};
use super::lab::Lab;
use std::fs;

const NOTE: &str = "Заметка.md";
const TRASHED: &str = ".trash/Заметка.md";

scenes!(
    versions_arrive_with_the_note_and_nobody_adds_their_own,
    edits_on_both_devices_leave_the_same_history_on_both,
    a_trashed_note_takes_its_history_to_every_trash_and_back,
    a_restored_version_arrives_as_an_edit_and_the_newer_text_stays_in_history,
    cleaned_versions_disappear_everywhere_and_the_note_stays,
    a_renamed_note_keeps_its_history_everywhere,
    an_edit_outlives_a_rename_on_another_device,
    history_of_a_note_that_is_gone_breaks_nothing,
);

pub fn versions_arrive_with_the_note_and_nobody_adds_their_own(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "первый")]);
    laptop.save(NOTE, "первый и второй");
    settle(cloud, &[&laptop, &phone]);
    let versions = laptop.version_files(NOTE);

    settle(cloud, &[&phone, &laptop]);

    assert!(!versions.is_empty() && phone.version_files(NOTE) == versions, "{versions:?}");
    assert_eq!(phone.read(NOTE).as_deref(), Some("первый и второй"));
}

pub fn edits_on_both_devices_leave_the_same_history_on_both(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "один\nдва\nтри\n")]);

    laptop.save(NOTE, "ОДИН\nдва\nтри\n");
    phone.save(NOTE, "один\nдва\nТРИ\n");
    settle(cloud, &[&laptop, &phone]);

    assert_eq!(laptop.read(NOTE).as_deref(), Some("ОДИН\nдва\nТРИ\n"));
    assert!(laptop.copies().is_empty() && laptop.version_files(NOTE).len() >= 3, "{:?}", laptop.version_files(NOTE));
}

pub fn a_trashed_note_takes_its_history_to_every_trash_and_back(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "первый")]);
    laptop.save(NOTE, "первый и второй");
    settle(cloud, &[&laptop, &phone]);
    let versions = laptop.version_files(NOTE);

    laptop.trash(NOTE);
    settle(cloud, &[&laptop, &phone]);
    assert_eq!((phone.version_files(NOTE).len(), phone.files_under(".trash/.aquilum").len() >= versions.len()), (0, true));

    phone.restore(TRASHED);
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((laptop.version_files(NOTE), laptop.read(NOTE).as_deref()), (versions, Some("первый и второй")));
    assert!(laptop.files_under(".trash").is_empty());
}

pub fn a_restored_version_arrives_as_an_edit_and_the_newer_text_stays_in_history(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "первый")]);
    phone.save(NOTE, "второй");
    settle(cloud, &[&laptop, &phone]);
    let versions = laptop.version_files(NOTE);

    laptop.restore_version(NOTE, &versions[0]);
    settle(cloud, &[&laptop, &phone]);

    assert_eq!(phone.read(NOTE).as_deref(), Some("первый"));
    assert!(phone.version_files(NOTE).len() > versions.len());
}

pub fn cleaned_versions_disappear_everywhere_and_the_note_stays(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "первый")]);
    laptop.save(NOTE, "первый и второй");
    settle(cloud, &[&laptop, &phone]);

    fs::remove_dir_all(laptop.root.join(".aquilum/history").join(NOTE)).unwrap();
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((phone.version_files(NOTE).len(), phone.read(NOTE).as_deref()), (0, Some("первый и второй")));
}

pub fn a_renamed_note_keeps_its_history_everywhere(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "первый")]);
    laptop.save(NOTE, "первый и второй");
    settle(cloud, &[&laptop, &phone]);
    let versions = laptop.version_files(NOTE).len();

    laptop.rename(NOTE, "Новое имя.md");
    settle(cloud, &[&laptop, &phone]);

    assert_eq!((phone.files(), phone.read("Новое имя.md").as_deref()), (vec!["Новое имя.md".to_owned()], Some("первый и второй")));
    assert_eq!(phone.version_files("Новое имя.md").len(), versions);
}

pub fn an_edit_outlives_a_rename_on_another_device(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "один\nдва\n")]);

    laptop.rename(NOTE, "Новое имя.md");
    phone.save(NOTE, "один\nдва\nтри\n");
    settle(cloud, &[&laptop, &phone]);

    assert!(laptop.kept_text().contains("один\nдва\nтри\n"));
    assert!(laptop.read("Новое имя.md").is_some());
}

pub fn history_of_a_note_that_is_gone_breaks_nothing(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "текст")]);

    phone.delete(NOTE);
    laptop.write(".aquilum/history/Нет такой.md/1000_aaaa_me.md", "версия без заметки");
    settle(cloud, &[&laptop, &phone]);

    assert_eq!(phone.read(".aquilum/history/Нет такой.md/1000_aaaa_me.md").as_deref(), Some("версия без заметки"));
    assert!(phone.files().is_empty());
}
