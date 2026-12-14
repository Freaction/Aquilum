use super::device::Device;
use crate::sync::dropbox::{Dropbox, CLIENT};
use crate::sync::polled::{Polled, Store};
use crate::sync::webdav::Credentials;
use crate::sync::{Account, Cloud, Outcome, Remote, RemoteFile, RemoteResult};
use crate::web_agent::{agent, web_agent};
use std::env;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

fn dropbox(folder: &str) -> Dropbox {
    let path = PathBuf::from(env::var("AQUILUM_DROPBOX_ACCOUNT").expect("путь к файлу токенов в AQUILUM_DROPBOX_ACCOUNT"));
    let account = match Account::open(CLIENT, web_agent("sync"), path.clone()).unwrap() {
        Some(account) => account,
        None => {
            let login = CLIENT.login(None).unwrap();
            eprintln!("ВОЙТИ: {}", login.url);
            let tokens = login.finish(&web_agent("sync"), &AtomicBool::new(false)).unwrap();
            Account::new(CLIENT, web_agent("sync"), path, tokens).unwrap()
        }
    };
    Dropbox::new(account, agent("sync", Duration::from_secs(60)), folder)
}

struct Remove<F: Fn() -> RemoteResult<()>>(F);

impl<F: Fn() -> RemoteResult<()>> Drop for Remove<F> {
    fn drop(&mut self) {
        if let Err(error) = (self.0)() {
            eprintln!("папка проверки в облаке не удалена: {error}");
        }
    }
}

fn clean(outcome: Outcome) {
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
}

fn folder() -> String {
    format!("Проверка {}", uuid::Uuid::new_v4().simple())
}

#[test]
#[ignore]
fn two_devices_sync_through_dropbox() {
    let remote = dropbox(&folder());
    let _remove = Remove(|| remote.remove());
    assert!(two_devices(&remote) < 1000);
}

#[test]
#[ignore]
fn two_devices_sync_through_a_password_cloud() {
    let value = |name: &str| env::var(name).unwrap_or_else(|_| panic!("нет переменной {name}"));
    let cloud = Cloud::ALL.into_iter().find(|cloud| cloud.key() == value("AQUILUM_CLOUD")).expect("ключ облака в AQUILUM_CLOUD");
    let preset = cloud.address().expect("в это облако входят не по паролю");
    let login = Credentials::new(preset, &env::var("AQUILUM_CLOUD_ADDRESS").unwrap_or_default(), &value("AQUILUM_CLOUD_USER"), &value("AQUILUM_CLOUD_PASSWORD")).unwrap();
    let remote = Polled::new(login.store(agent("sync", Duration::from_secs(60)), &folder()).unwrap(), Duration::ZERO);
    let root = RemoteFile { path: String::new(), id: String::new(), rev: String::new(), checksum: String::new(), size: 0, modified: 0 };
    let _remove = Remove(|| remote.store.remove(&root));
    let drift = two_devices(&remote);
    eprintln!("дата файла на втором устройстве разошлась на {drift} мс: {}", if drift < 1000 { "сервер хранит дату" } else { "сервер ставит свою дату" });
}

fn two_devices(remote: &dyn Remote) -> u64 {
    let (laptop, phone) = (Device::new(), Device::new());
    laptop.write("Заметка.md", "один\nдва\nтри\n");
    laptop.write("Папка/Вложение.bin", "\u{0}\u{1}\u{2}");
    clean(laptop.sync(remote));
    clean(phone.sync(remote));
    assert_eq!(phone.read("Заметка.md").as_deref(), Some("один\nдва\nтри\n"));
    let drift = phone.modified("Заметка.md").abs_diff(laptop.modified("Заметка.md"));

    laptop.write("Заметка.md", "ОДИН\nдва\nтри\n");
    phone.write("Заметка.md", "один\nдва\nтри!\n");
    clean(laptop.sync(remote));
    clean(phone.sync(remote));
    clean(laptop.sync(remote));
    assert_eq!(laptop.read("Заметка.md").as_deref(), Some("ОДИН\nдва\nтри!\n"));
    assert_eq!(phone.read("Заметка.md").as_deref(), Some("ОДИН\nдва\nтри!\n"));

    phone.delete("Папка/Вложение.bin");
    clean(phone.sync(remote));
    clean(laptop.sync(remote));
    assert!(laptop.read("Папка/Вложение.bin").is_none());

    laptop.delete("Заметка.md");
    clean(laptop.sync(remote));
    clean(phone.sync(remote));
    assert_eq!(phone.files(), Vec::<String>::new());
    drift
}
