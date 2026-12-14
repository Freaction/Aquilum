use super::scenes::{device, scenes, settle, shared};
use super::lab::Lab;

const NOTE: &str = "Заметка.md";
const NAMES: [&str; 5] = ["Папка с пробелом/100% #1.md", "a+b & c.md", "Глубоко/Ещё глубже/И ещё/Заметка.md", "Файл без расширения", ".скрытая папка/Заметка.md"];

scenes!(
    the_first_sync_of_three_devices_is_the_union,
    files_of_any_kind_and_name_travel_whole,
    the_same_new_note_on_both_devices_is_one_note,
    different_new_notes_with_one_name_both_survive,
    a_file_that_is_not_text_changed_on_both_devices_keeps_both,
    a_conflict_copy_travels_as_a_file_and_breeds_no_copies,
    a_note_deleted_on_both_devices_stays_deleted,
    a_note_deleted_and_made_again_before_the_sync_arrives,
    a_note_added_to_a_folder_trashed_elsewhere_survives,
    a_different_line_edited_on_each_of_three_devices_merges_into_one_note,
);

pub fn the_first_sync_of_three_devices_is_the_union(cloud: &dyn Lab) {
    let devices = [device(), device(), device()];
    devices.iter().enumerate().for_each(|(index, device)| device.write(&format!("Своя {index}.md"), "текст"));

    settle(cloud, &[&devices[0], &devices[1], &devices[2]]);

    assert_eq!(devices[2].files(), ["Своя 0.md", "Своя 1.md", "Своя 2.md"]);
}

pub fn files_of_any_kind_and_name_travel_whole(cloud: &dyn Lab) {
    let (laptop, phone) = (device(), device());
    let bytes: Vec<u8> = (0..=255).cycle().take(70_000).collect();
    NAMES.iter().for_each(|name| laptop.write(name, name));
    laptop.write_bytes("Картинка.png", &bytes);
    laptop.write_bytes("Пустой.md", b"");

    settle(cloud, &[&laptop, &phone]);

    assert_eq!(std::fs::read(phone.root.join("Картинка.png")).unwrap(), bytes);
    assert_eq!(phone.read("Пустой.md").as_deref(), Some(""));
    assert!(NAMES.iter().all(|name| phone.read(name).as_deref() == Some(name)));
}

pub fn the_same_new_note_on_both_devices_is_one_note(cloud: &dyn Lab) {
    let (laptop, phone) = (device(), device());
    laptop.write(NOTE, "одинаковый текст");
    phone.write(NOTE, "одинаковый текст");

    settle(cloud, &[&laptop, &phone]);

    assert_eq!(laptop.files(), [NOTE]);
}

pub fn different_new_notes_with_one_name_both_survive(cloud: &dyn Lab) {
    let (laptop, phone) = (device(), device());
    laptop.write(NOTE, "с ноутбука");
    phone.write(NOTE, "с телефона");

    settle(cloud, &[&laptop, &phone]);

    let kept = phone.kept_text();
    assert!(kept.contains("с ноутбука") && kept.contains("с телефона"), "{kept}");
}

pub fn a_file_that_is_not_text_changed_on_both_devices_keeps_both(cloud: &dyn Lab) {
    let (laptop, phone) = (device(), device());
    laptop.write_bytes("Картинка.png", &[0, 159, 146, 150]);
    settle(cloud, &[&laptop, &phone]);

    laptop.write_bytes("Картинка.png", &[1, 159, 146, 150, 1]);
    phone.write_bytes("Картинка.png", &[2, 159, 146, 150, 2, 2]);
    settle(cloud, &[&laptop, &phone]);

    let mut sizes: Vec<_> = phone.files().iter().map(|path| std::fs::read(phone.root.join(path)).unwrap().len()).collect();
    sizes.sort_unstable();
    assert_eq!(sizes, [5, 6]);
}

pub fn a_conflict_copy_travels_as_a_file_and_breeds_no_copies(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "общая строка\n")]);
    laptop.write(NOTE, "строка ноутбука\n");
    phone.write(NOTE, "строка телефона\n");
    settle(cloud, &[&laptop, &phone]);
    let copies = laptop.copies();

    laptop.write(&copies[0], "копию дописали\n");
    settle(cloud, &[&phone, &laptop]);

    assert_eq!((copies.len(), phone.copies()), (1, copies.clone()));
    assert_eq!(phone.read(&copies[0]).as_deref(), Some("копию дописали\n"));
}

pub fn a_note_deleted_on_both_devices_stays_deleted(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "текст"), ("Остаётся.md", "другой")]);

    laptop.trash(NOTE);
    phone.delete(NOTE);
    settle(cloud, &[&laptop, &phone]);

    assert_eq!(phone.files(), ["Остаётся.md"]);
}

pub fn a_note_deleted_and_made_again_before_the_sync_arrives(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "старый")]);

    laptop.trash(NOTE);
    laptop.write(NOTE, "новый");
    settle(cloud, &[&laptop, &phone]);

    assert_eq!(phone.read(NOTE).as_deref(), Some("новый"));
}

pub fn a_note_added_to_a_folder_trashed_elsewhere_survives(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[("Папка/Старая.md", "старая")]);

    laptop.trash("Папка");
    phone.write("Папка/Новая.md", "новая");
    settle(cloud, &[&laptop, &phone]);

    assert_eq!(laptop.files(), ["Папка/Новая.md"]);
    assert_eq!(laptop.read("Папка/Новая.md").as_deref(), Some("новая"));
}

pub fn a_different_line_edited_on_each_of_three_devices_merges_into_one_note(cloud: &dyn Lab) {
    let (laptop, phone) = shared(cloud, &[(NOTE, "один\nдва\nтри\n")]);
    let tablet = device();
    settle(cloud, &[&laptop, &phone, &tablet]);

    laptop.save(NOTE, "ОДИН\nдва\nтри\n");
    phone.save(NOTE, "один\nДВА\nтри\n");
    tablet.save(NOTE, "один\nдва\nТРИ\n");
    settle(cloud, &[&laptop, &phone, &tablet]);

    assert_eq!((tablet.read(NOTE).as_deref(), tablet.files()), (Some("ОДИН\nДВА\nТРИ\n"), vec![NOTE.to_owned()]));
}
