use super::device::Device;
use super::fake::FakeRemote;
use crate::sync::role::{assign, settle, COPY, MAIN};
use crate::sync::{Records, Remote, RemoteError, SyncError};

struct Laptop {
    device: Device,
    copy: Records,
}

impl Laptop {
    fn new() -> Self {
        Self { device: Device::new(), copy: Records::memory().unwrap() }
    }

    fn sync(&self, cloud: &FakeRemote, backup: &FakeRemote) -> usize {
        let synced = self.device.sync(cloud);
        self.device.backup.set(true);
        let copied = self.device.sync_on(backup, &self.copy);
        self.device.backup.set(false);
        assert!(synced.failed.is_empty() && copied.failed.is_empty(), "проход с ошибкой");
        copied.progress.total
    }
}

fn erase(remote: &FakeRemote, path: &str) {
    let file = remote.snapshot().unwrap().1.into_iter().find(|file| file.path == path).unwrap();
    remote.delete(&file).unwrap();
}

#[test]
fn the_copy_gets_every_note_and_nothing_comes_back_from_it() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    yandex.put("Чужая.md", "лежала в папке копии");
    let laptop = Laptop::new();
    laptop.device.write("Заметка.md", "текст");
    laptop.device.write("Папка/Вложенная.md", "ещё");

    laptop.sync(&dropbox, &yandex);

    assert_eq!(yandex.paths(), ["Заметка.md", "Папка/Вложенная.md", "Чужая.md"]);
    assert_eq!(laptop.device.files(), ["Заметка.md", "Папка/Вложенная.md"]);
    assert_eq!(dropbox.paths(), laptop.device.files());
    assert_eq!(laptop.sync(&dropbox, &yandex), 0, "второй проход копии ничего не делает");
}

#[test]
fn edits_and_deletions_made_in_the_copy_are_undone() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    let laptop = Laptop::new();
    laptop.device.write("Заметка.md", "моя версия");
    laptop.device.write("Список.md", "один");
    laptop.sync(&dropbox, &yandex);

    yandex.put("Заметка.md", "испорчено в облаке");
    erase(&yandex, "Список.md");
    laptop.sync(&dropbox, &yandex);

    assert_eq!(yandex.text("Заметка.md").as_deref(), Some("моя версия"));
    assert_eq!(yandex.text("Список.md").as_deref(), Some("один"));
    assert_eq!(laptop.device.read("Заметка.md").as_deref(), Some("моя версия"));
    assert!(laptop.device.copies().is_empty(), "правка в копии — не конфликт");
}

#[test]
fn edits_from_other_devices_and_deletions_reach_the_copy() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    let (laptop, phone) = (Laptop::new(), Device::new());
    laptop.device.write("Старая.md", "удалю");
    laptop.sync(&dropbox, &yandex);
    phone.sync(&dropbox);

    phone.write("С телефона.md", "привет");
    phone.sync(&dropbox);
    laptop.device.delete("Старая.md");
    laptop.sync(&dropbox, &yandex);

    assert_eq!(yandex.paths(), ["С телефона.md"]);
    assert_eq!(yandex.text("С телефона.md").as_deref(), Some("привет"));
}

#[test]
fn an_emptied_copy_is_filled_again() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    let laptop = Laptop::new();
    laptop.device.write("Заметка.md", "текст");
    laptop.sync(&dropbox, &yandex);

    yandex.wipe_and_expire();
    laptop.sync(&dropbox, &yandex);

    assert_eq!(yandex.paths(), ["Заметка.md"]);
    assert_eq!(laptop.device.files(), ["Заметка.md"]);
}

fn pass(device: &Device, remote: &FakeRemote, records: &Records, backup: bool) {
    device.backup.set(backup);
    let outcome = device.sync_on(remote, records);
    device.backup.set(false);
    assert!(outcome.failed.is_empty(), "проход с ошибкой");
}

#[test]
fn swapping_the_roles_keeps_the_records_and_uploads_nothing_again() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    let (laptop, phone) = (Laptop::new(), Laptop::new());
    laptop.device.write("Заметка.md", "текст");
    laptop.sync(&dropbox, &yandex);
    phone.sync(&dropbox, &yandex);
    let uploads = (dropbox.uploads(), yandex.uploads());

    for device in [&laptop, &phone] {
        pass(&device.device, &dropbox, &device.device.records, true);
        pass(&device.device, &yandex, &device.copy, false);
    }
    assert_eq!((dropbox.uploads(), yandex.uploads()), uploads, "смена ролей ничего не перезаливает");

    phone.device.write("Заметка.md", "с телефона");
    pass(&phone.device, &yandex, &phone.copy, false);
    pass(&laptop.device, &yandex, &laptop.copy, false);
    assert_eq!(laptop.device.read("Заметка.md").as_deref(), Some("с телефона"));
    pass(&laptop.device, &dropbox, &laptop.device.records, true);
    assert_eq!(dropbox.text("Заметка.md").as_deref(), Some("с телефона"), "в копию уходит новая правка");
    assert!(laptop.device.copies().is_empty() && phone.device.copies().is_empty(), "без конфликтов");
}

fn role(top: &FakeRemote, cached: bool, fresh: bool, used: bool) -> Result<bool, SyncError> {
    settle(top, cached, fresh, || Ok(used))
}

fn taken(role: Result<bool, SyncError>) -> bool {
    matches!(role, Err(SyncError::Remote(RemoteError::Taken)))
}

#[test]
fn the_role_lives_in_the_cloud_and_every_device_follows_it() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    assert!(!role(&dropbox, false, false, true).unwrap(), "облако без меток синхронизирует");
    assert!(taken(role(&dropbox, true, true, true)), "облако, где уже лежат базы, копией не взять");
    assert!(role(&yandex, true, true, false).unwrap(), "пустое облако берётся копией");
    assert_eq!(yandex.paths(), [COPY]);
    assert!(role(&yandex, false, false, false).unwrap(), "другое устройство видит, что облако — копия");

    erase(&yandex, COPY);
    assert!(role(&yandex, true, false, false).unwrap(), "метка, удалённая руками, возвращается");
    assert_eq!(yandex.paths(), [COPY]);

    assign(&yandex, false).unwrap();
    assign(&dropbox, true).unwrap();
    assert_eq!((dropbox.paths(), yandex.paths()), (vec![COPY.to_owned()], vec![MAIN.to_owned()]), "роли меняются сразу, без прохода");
    assert!(role(&dropbox, false, false, true).unwrap(), "другое устройство узнаёт, что Dropbox теперь копия");
    assert!(!role(&yandex, true, false, false).unwrap(), "и что Яндекс основной");
    assert!(taken(role(&yandex, true, true, false)), "основное облако копией не взять");
}

#[test]
fn a_new_empty_vault_is_restored_from_the_copy_once() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    let laptop = Laptop::new();
    laptop.device.write("Заметка.md", "текст");
    laptop.device.write("Папка/Вложенная.md", "ещё");
    laptop.sync(&dropbox, &yandex);
    let uploads = yandex.uploads();

    let restored = Device::new();
    restored.alone.set(true);
    restored.backup.set(true);
    restored.sync(&yandex);
    assert_eq!(restored.files(), ["Заметка.md", "Папка/Вложенная.md"]);
    assert_eq!(yandex.uploads(), uploads, "восстановление ничего не отправляет");

    yandex.put("Чужая.md", "положили руками");
    restored.write("Новая.md", "после восстановления");
    restored.sync(&yandex);
    assert_eq!(restored.files(), ["Заметка.md", "Новая.md", "Папка/Вложенная.md"], "дальше из копии снова ничего не скачивается");
    assert_eq!(yandex.text("Новая.md").as_deref(), Some("после восстановления"));
}

#[test]
fn a_copy_does_not_restore_when_the_device_has_a_main_cloud() {
    let (dropbox, yandex) = (FakeRemote::default(), FakeRemote::default());
    let laptop = Laptop::new();
    laptop.device.write("Заметка.md", "текст");
    laptop.sync(&dropbox, &yandex);

    let phone = Device::new();
    phone.backup.set(true);
    phone.sync(&yandex);

    assert!(phone.files().is_empty(), "скачивает основное облако, а не копия");
}
