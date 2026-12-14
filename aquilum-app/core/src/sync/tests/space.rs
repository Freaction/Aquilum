use super::device::Device;
use super::lab::{Fault, Lab, Op};
use super::scenes::scenes;
use crate::sync::transfer::TRANSFERS;
use crate::sync::Space;

scenes!(
    a_full_cloud_is_asked_first_and_takes_only_what_fits_while_downloads_go_on,
    a_cloud_that_hides_its_space_stops_at_the_first_refusal,
    shrinking_edits_deletions_and_empty_notes_pass_through_a_cloud_without_space,
    a_cloud_without_space_with_nothing_to_send_is_not_even_asked,
);

fn sorted(cloud: &dyn Lab) -> Vec<String> {
    let mut paths = cloud.paths();
    paths.sort();
    paths
}

pub fn a_full_cloud_is_asked_first_and_takes_only_what_fits_while_downloads_go_on(cloud: &dyn Lab) {
    cloud.put("Из облака.md", "x");
    cloud.leave(10, true);
    let device = Device::new();
    for (name, text) in [("А.md", "1234"), ("Б.md", "5678"), ("В.md", "длинная заметка"), ("Пустая.md", "")] {
        device.write(name, text);
    }

    let outcome = device.sync(cloud);

    assert_eq!(outcome.full, Some(Space { files: 1, needed: 37, free: Some(10) }), "не поместился один файл, и видно, сколько места нужно");
    assert!(outcome.failed.is_empty(), "отказов облака не было: {:?}", outcome.failed.iter().map(|(path, _)| path).collect::<Vec<_>>());
    assert_eq!(cloud.attempts(), 3, "в облако не ушло ни одного файла, который не помещается");
    assert_eq!(sorted(cloud), ["А.md", "Б.md", "Из облака.md", "Пустая.md"]);
    assert_eq!(device.read("Из облака.md").as_deref(), Some("x"), "скачивание идёт и без места в облаке");
    assert!(device.records.state("cursor").unwrap().is_some(), "облако не считается изменившимся, лишних проходов нет");

    cloud.leave(1000, true);
    let freed = device.sync(cloud);
    assert_eq!((freed.full, freed.failed.len()), (None, 0), "после освобождения места остальное уходит само");
    assert_eq!(cloud.text("В.md").as_deref(), Some("длинная заметка"));
}

pub fn a_cloud_that_hides_its_space_stops_at_the_first_refusal(cloud: &dyn Lab) {
    cloud.leave(0, false);
    let device = Device::new();
    for index in 0..40 {
        device.write(&format!("Заметка {index:02}.md"), "текст");
    }

    let outcome = device.sync(cloud);

    assert_eq!(outcome.full, Some(Space { files: 40, needed: 400, free: None }));
    assert!(cloud.attempts() <= 2 * TRANSFERS, "после отказа облака отправка не продолжается: {} попыток", cloud.attempts());
    assert!(cloud.paths().is_empty());
    assert!(device.sync(cloud).full.is_some(), "следующий проход тоже останавливается сразу");
    assert!(cloud.attempts() <= 4 * TRANSFERS);
}

pub fn shrinking_edits_deletions_and_empty_notes_pass_through_a_cloud_without_space(cloud: &dyn Lab) {
    let device = Device::new();
    device.write("Заметка.md", "длинный текст заметки");
    device.write("Лишняя.md", "удалить");
    device.sync(cloud);
    cloud.leave(0, true);
    assert_eq!(cloud.free().unwrap(), Some(0));

    device.write("Заметка.md", "кратко");
    device.write("Пустая.md", "");
    device.delete("Лишняя.md");
    let outcome = device.sync(cloud);

    assert_eq!((outcome.full, outcome.failed.len()), (None, 0));
    assert_eq!(cloud.text("Заметка.md").as_deref(), Some("кратко"));
    assert_eq!(sorted(cloud), ["Заметка.md", "Пустая.md"]);
}

pub fn a_cloud_without_space_with_nothing_to_send_is_not_even_asked(cloud: &dyn Lab) {
    cloud.put("Заметка.md", "текст");
    cloud.leave(0, true);
    cloud.fail(Op::Space, "", Fault::Refused);
    let device = Device::new();

    let outcome = device.sync(cloud);

    assert_eq!((outcome.full, outcome.failed.len()), (None, 0));
    assert_eq!(device.read("Заметка.md").as_deref(), Some("текст"));
}
