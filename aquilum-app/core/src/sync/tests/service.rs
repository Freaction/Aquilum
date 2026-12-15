use super::lab::{Fault, Lab, Op};
use super::device::{Device, LIMIT, LIMITED, NOTES_ONLY};
use super::fake::FakeRemote;
use crate::search::paths::canonical_path;
use crate::settings::models::SyncSettings;
use crate::sync::service::{start_over, SyncService};
use crate::sync::{Cloud, Large, Remote, RemoteError, SyncError, SyncStatus, Tokens};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const QUIET: Duration = Duration::from_millis(300);

fn started(device: &Device, remote: &Arc<FakeRemote>, folder: &Path) -> SyncService {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("dropbox.json"), "{}").unwrap();
    let remote = Arc::clone(remote);
    let service = SyncService::with(crate::sync::Cloud::Dropbox, folder.to_path_buf(), folder.join(crate::log::FILE), Box::new(move |_, _| Ok(Arc::clone(&remote) as Arc<dyn Remote>)));
    service.start(Arc::downgrade(&device.core), Vec::new());
    service.set_vault(Some((device.root.clone(), device.scope.get())), 0);
    service
}

fn finish(service: SyncService) {
    let shared = Arc::clone(&service.shared);
    drop(service);
    until("поток синхронизации завершился", || Arc::strong_count(&shared) == 1);
}

fn synced(service: &SyncService) -> bool {
    service.status() == SyncStatus::Ready && service.last().is_some()
}

fn until(what: &str, condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(20), "не дождались: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn settled(service: &SyncService) -> u64 {
    let seen = std::cell::Cell::new(service.passes());
    until("проходы затихли", || {
        thread::sleep(QUIET);
        synced(service) && seen.replace(service.passes()) == service.passes()
    });
    seen.get()
}

fn failed_after(service: &SyncService, passes: u64) {
    until("проход с ошибкой", || service.passes() > passes && !matches!(service.status(), SyncStatus::Running(_)));
}

fn retry_in(service: &SyncService) -> Duration {
    service.due().unwrap().saturating_duration_since(Instant::now())
}

#[test]
fn turning_the_vault_off_holds_the_pass_until_it_is_turned_on() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    remote.slow_transfers(Duration::from_millis(5));
    for index in 0..100 {
        device.write(&format!("Заметка {index}.md"), &index.to_string());
    }
    let service = started(&device, &remote, folder.path());
    until("проход начал отправку", || matches!(service.status(), SyncStatus::Running(progress) if progress.done >= 1));
    service.set_vault(Some((device.root.clone(), SyncSettings { enabled: false, ..NOTES_ONLY })), 0);
    thread::sleep(QUIET);
    let sent = remote.paths().len();

    for _ in 0..3 {
        service.request(Duration::ZERO);
    }
    thread::sleep(QUIET);

    assert!(sent < 100);
    assert_eq!(remote.paths().len(), sent);
    service.set_vault(Some((device.root.clone(), NOTES_ONLY)), 0);
    until("проход завершился", || synced(&service));
    assert_eq!(remote.paths().len(), 100);
    finish(service);
}

#[test]
fn after_a_pass_nothing_starts_by_itself_until_the_hidden_hourly_check() {
    let (laptop, phone, remote, folder) = (Device::new(), Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    laptop.write("Заметка.md", "текст");
    laptop.sync(remote.as_ref());
    let service = started(&phone, &remote, folder.path());
    until("проход завершился", || synced(&service));
    let passes = service.passes();

    thread::sleep(QUIET);

    assert_eq!(service.passes(), passes, "без правок и без изменений в облаке проход не запускается");
    assert!(service.due().is_some_and(|due| due > Instant::now() + Duration::from_secs(50 * 60)));
    finish(service);
}

#[test]
fn edits_in_a_row_wait_for_a_pause_but_not_longer_than_half_a_minute() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    let service = started(&device, &remote, folder.path());
    until("проход завершился", || synced(&service));
    let start = Instant::now();

    service.request(Duration::from_secs(3));
    service.request(Duration::from_secs(10));
    assert!(service.due().is_some_and(|due| due > start + Duration::from_secs(9)), "новая правка откладывает проход");
    service.request(Duration::from_secs(60 * 60));
    assert!(service.due().is_some_and(|due| due <= Instant::now() + Duration::from_secs(30)), "но не дальше полуминуты от первой");
    finish(service);
}

#[test]
fn a_change_in_the_cloud_arrives_without_an_edit_here() {
    let (laptop, phone, remote, folder) = (Device::new(), Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    laptop.write("Заметка.md", "один");
    laptop.sync(remote.as_ref());
    let service = started(&phone, &remote, folder.path());
    until("первый проход", || synced(&service) && phone.read("Заметка.md").is_some());

    laptop.write("Заметка.md", "два");
    laptop.sync(remote.as_ref());

    until("правка пришла из облака", || phone.read("Заметка.md").as_deref() == Some("два"));
    finish(service);
}

#[test]
fn only_real_edits_count_as_touched() {
    let (laptop, phone, remote, folder) = (Device::new(), Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    laptop.write("Заметка.md", "из облака");
    laptop.write("Удалить.md", "лишнее");
    laptop.write("Папка/Вложенная.md", "в папке");
    laptop.sync(remote.as_ref());
    let service = started(&phone, &remote, folder.path());
    until("проход завершился", || synced(&service));
    let touched = |name: &str| service.touched(&[canonical_path(&phone.root).join(name)], false);

    assert!(!touched("Заметка.md"), "скачанный синхронизацией файл — не правка");
    phone.write(".obsidian/Заметка.md", "скрытое");
    phone.write(".trash/Старое.md", "корзина вне настроек");
    assert!(!touched(".obsidian/Заметка.md") && !touched(".trash/Старое.md"));
    phone.write("Заметка.md", "правка здесь");
    phone.write("Новая.md", "новая");
    fs::remove_file(phone.root.join("Удалить.md")).unwrap();
    fs::remove_dir_all(phone.root.join("Папка")).unwrap();
    assert!(touched("Заметка.md") && touched("Новая.md") && touched("Удалить.md") && touched("Папка"));
    assert!(service.touched(&[], true), "пересканирование папки — всегда проход");
    finish(service);
}

#[test]
fn large_files_and_the_size_are_known_without_the_cloud() {
    let (device, remote, folder) = (Device::with(LIMITED), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    remote.fail(Op::Any, "", Fault::Offline);
    device.write("Видео.mp4", &"в".repeat(LIMIT as usize / 2 + 1));
    device.write("Заметка.md", "текст");

    let service = started(&device, &remote, folder.path());
    until("проход упал без сети", || service.status() == SyncStatus::Offline);

    assert_eq!(service.large(), vec![Large { path: "Видео.mp4".to_owned(), size: LIMIT + 2, kept: true }]);
    assert_eq!(service.size().synced, 10);
    finish(service);
}

#[test]
fn a_pass_without_network_is_offline_and_waits_for_its_turn() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    device.write("Заметка.md", "текст");
    remote.fail(Op::Any, "", Fault::Offline);

    let service = started(&device, &remote, folder.path());
    until("проход упал без сети", || !matches!(service.status(), SyncStatus::Ready | SyncStatus::Running(_)));

    assert_eq!(service.status(), SyncStatus::Offline);
    assert!(service.due().is_some_and(|due| due > Instant::now() + Duration::from_secs(50) && due <= Instant::now() + Duration::from_secs(60)), "повтор через минуту");
    finish(service);
}

#[test]
fn the_cloud_vaults_need_a_login() {
    let (remote, folder) = (Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    let service = SyncService::with(crate::sync::Cloud::Dropbox, folder.path().to_path_buf(), folder.path().join(crate::log::FILE), Box::new(move |_, _| Ok(Arc::clone(&remote) as Arc<dyn Remote>)));

    assert!(matches!(service.vaults(), Err(SyncError::Remote(RemoteError::Auth))));
}

#[test]
fn sending_a_large_file_marks_it_at_once_and_uploads_it() {
    let (device, remote, folder) = (Device::with(LIMITED), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    device.write("Видео.mp4", &"в".repeat(LIMIT as usize / 2 + 1));
    let service = started(&device, &remote, folder.path());
    until("большой файл в списке", || service.large().first().is_some_and(|large| large.kept));
    until("проход завершился", || synced(&service));

    service.allow(vec!["Видео.mp4".to_owned()]);

    assert!(!service.large()[0].kept);
    until("файл в облаке", || remote.paths() == vec!["Видео.mp4".to_owned()]);
    finish(service);
}

#[test]
fn the_backup_cloud_takes_its_turn_writes_to_its_own_folder_and_brings_nothing_back() {
    let device = Device::new();
    let (dropbox, yandex) = (Arc::new(FakeRemote::default()), Arc::new(FakeRemote::default()));
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    dropbox.slow_transfers(Duration::from_millis(2));
    yandex.slow_transfers(Duration::from_millis(2));
    yandex.put(crate::sync::role::COPY, "");
    yandex.put("Чужая.md", "в папке копии");
    for index in 0..30 {
        device.write(&format!("Заметка {index}.md"), &index.to_string());
    }
    fs::create_dir_all(two.path()).unwrap();
    fs::write(two.path().join("backup"), crate::sync::shared::FRESH).unwrap();
    let names = Arc::new(std::sync::Mutex::new(Vec::new()));

    let sync = started(&device, &dropbox, one.path());
    let copy = {
        fs::write(two.path().join("dropbox.json"), "{}").unwrap();
        let (remote, names) = (Arc::clone(&yandex), Arc::clone(&names));
        let service = SyncService::with(crate::sync::Cloud::Dropbox, two.path().to_path_buf(), two.path().join(crate::log::FILE), Box::new(move |_, name| {
            names.lock().unwrap().push(name.to_owned());
            Ok(Arc::clone(&remote) as Arc<dyn Remote>)
        }));
        service.start(Arc::downgrade(&device.core), Vec::new());
        service.set_vault(Some((device.root.clone(), NOTES_ONLY)), 0);
        service
    };
    until("синхронизация и копия прошли", || synced(&sync) && synced(&copy) && yandex.paths().len() == 32);

    assert!(copy.backup() && !sync.backup());
    let base = device.root.file_name().unwrap().to_string_lossy().into_owned();
    assert!(names.lock().unwrap().iter().filter(|name| !name.is_empty()).all(|name| *name == base), "{:?}", names.lock().unwrap());
    assert!(device.read("Чужая.md").is_none(), "из копии ничего не скачивается");
    assert_eq!(dropbox.paths().len(), 30);
    [sync, copy].into_iter().for_each(finish);
}

#[test]
fn disconnecting_forgets_the_backup_role() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("dropbox.json"), "{}").unwrap();
    fs::write(folder.path().join("backup"), crate::sync::shared::FRESH).unwrap();
    let service = SyncService::with(crate::sync::Cloud::Dropbox, folder.path().to_path_buf(), folder.path().join(crate::log::FILE), Box::new(|_, _| Err(RemoteError::Auth.into())));
    assert!(service.backup());

    service.disconnect().unwrap();

    assert!(!service.backup() && !service.status().connected());
}

#[test]
fn a_copy_becomes_the_main_cloud_at_once_without_a_vault_or_a_pass() {
    let (folder, remote) = (tempfile::tempdir().unwrap(), Arc::new(FakeRemote::default()));
    fs::write(folder.path().join("dropbox.json"), "{}").unwrap();
    fs::write(folder.path().join("backup"), crate::sync::shared::FRESH).unwrap();
    let cloud = Arc::clone(&remote);
    let service = SyncService::with(crate::sync::Cloud::Dropbox, folder.path().to_path_buf(), folder.path().join(crate::log::FILE), Box::new(move |_, _| Ok(Arc::clone(&cloud) as Arc<dyn Remote>)));

    service.shared.hold(false);
    assert!(!service.backup(), "роль на устройстве меняется сразу");
    for _ in 0..2 {
        service.shared.assign(false).unwrap();
        assert_eq!(remote.paths(), [crate::sync::role::MAIN], "повторное нажатие ничего не ломает");
    }

    service.shared.hold(true);
    service.shared.assign(true).unwrap();
    assert!(service.backup());
    assert_eq!(remote.paths(), [crate::sync::role::COPY]);
}

fn tokens() -> Tokens {
    Tokens { access: "доступ".into(), refresh: "обновление".into(), expires: 0 }
}

fn signed_in(folder: &Path, account: Option<&str>) -> bool {
    start_over(Cloud::Dropbox, folder, tokens(), false, |_| account.map(str::to_owned)).unwrap()
}

#[test]
fn signing_in_again_to_the_same_account_keeps_what_was_synced() {
    let folder = tempfile::tempdir().unwrap();
    signed_in(folder.path(), Some("dbid:1"));
    let records = folder.path().join("ключ.sqlite3");
    fs::write(&records, "записи").unwrap();

    assert!(signed_in(folder.path(), Some("dbid:1")));

    assert!(records.is_file() && folder.path().join("dropbox.json").is_file());
}

#[test]
fn signing_in_to_another_or_an_unknown_account_starts_over_but_keeps_the_login() {
    for (before, after) in [(Some("dbid:1"), Some("dbid:2")), (Some("dbid:1"), None), (None, Some("dbid:1")), (None, None)] {
        let folder = tempfile::tempdir().unwrap();
        signed_in(folder.path(), before);
        let records = folder.path().join("ключ.sqlite3");
        fs::write(&records, "записи").unwrap();
        fs::create_dir_all(folder.path().join("staging")).unwrap();

        assert!(!signed_in(folder.path(), after), "{before:?} → {after:?}");

        assert!(!records.exists() && !folder.path().join("staging").exists(), "{before:?} → {after:?}");
        assert!(folder.path().join("dropbox.json").is_file());
        assert_eq!(fs::read_to_string(folder.path().join("account-id")).ok().as_deref(), after);
    }
}

#[test]
fn a_pass_that_starts_failing_is_written_to_the_log_once_and_so_is_the_recovery() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    device.write("Заметка.md", "текст");
    remote.fail(Op::Upload, "", Fault::Refused);
    let service = started(&device, &remote, folder.path());
    until("проход с ошибкой", || matches!(service.status(), SyncStatus::Unsynced { .. }));
    let passes = service.passes();
    service.request(Duration::ZERO);
    failed_after(&service, passes);

    remote.heal();
    service.request(Duration::ZERO);
    until("проход завершился", || synced(&service));

    let log = || fs::read_to_string(folder.path().join(crate::log::FILE)).unwrap_or_default();
    until("восстановление в логе", || log().contains("проход снова завершается без ошибок"));
    let log = log();
    assert_eq!(log.matches("проход не завершён: не синхронизировано файлов: 1, первый — Заметка.md").count(), 1, "{log}");
    assert_eq!(log.matches("проход снова завершается без ошибок").count(), 1, "{log}");
    finish(service);
}

#[test]
fn after_sending_an_edit_one_check_follows_and_then_nothing_runs() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    let service = started(&device, &remote, folder.path());
    until("первый проход", || synced(&service));
    let before = service.passes();

    device.write("Заметка.md", "текст");
    service.request(Duration::ZERO);
    until("правка ушла", || remote.text("Заметка.md").is_some() && synced(&service));
    let settled = settled(&service);
    thread::sleep(QUIET * 3);

    assert_eq!(service.passes(), settled, "после своей отправки проходы затихают");
    assert!(settled - before <= 2, "{} проходов на одну правку", settled - before);
    finish(service);
}

#[test]
fn a_change_seen_while_a_pass_runs_asks_for_no_second_pass() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    let service = started(&device, &remote, folder.path());
    until("первый проход", || synced(&service));
    let before = service.passes();
    let (shared, cloud) = (Arc::clone(&service.shared), Arc::clone(&remote));
    remote.once_after("changed", move || {
        shared.change(|state| state.running = Some(crate::sync::Progress::default()));
        cloud.put("Чужая.md", "текст");
    });
    thread::sleep(QUIET * 2);

    assert_eq!(service.passes(), before, "идущий проход и так увидит изменение, второй за ним не нужен");
    finish(service);
}

#[test]
fn a_change_already_taken_by_a_finished_pass_asks_for_no_new_one() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    let service = started(&device, &remote, folder.path());
    until("первый проход", || synced(&service));
    let before = service.passes();
    let (shared, cloud, root) = (Arc::clone(&service.shared), Arc::clone(&remote), device.root.clone());
    remote.once_after("changed", move || {
        cloud.put("Чужая.md", "текст");
        let cursor = cloud.snapshot().unwrap().0;
        shared.records(&root).unwrap().commit(&cursor, &NOTES_ONLY.fingerprint()).unwrap();
        shared.change(|state| state.passes += 1);
    });
    until("проход принял изменение", || service.passes() > before);
    thread::sleep(QUIET * 2);

    assert_eq!(service.passes(), before + 1, "проверка со старым курсором запустила лишний проход");
    finish(service);
}

#[test]
fn the_pause_between_retries_doubles_from_a_minute_up_to_an_hour() {
    let minutes: Vec<u64> = (1..=8).map(|failures| crate::sync::worker::retry_after(failures).as_secs() / 60).collect();

    assert_eq!(minutes, [1, 2, 4, 8, 16, 32, 60, 60]);
}

#[test]
fn a_failure_that_stays_is_retried_ever_more_rarely_but_edits_still_go_at_once() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    let service = started(&device, &remote, folder.path());
    until("первый проход", || synced(&service));
    remote.fail(Op::Upload, "", Fault::Refused);
    device.write("Заметка.md", "текст");

    let mut waits = Vec::new();
    for _ in 0..3 {
        let passes = service.passes();
        service.request(Duration::ZERO);
        failed_after(&service, passes);
        waits.push(retry_in(&service).as_secs().div_ceil(60));
    }
    let passes = service.passes();
    thread::sleep(QUIET);

    assert_eq!(waits, [1, 2, 4]);
    assert_eq!(service.passes(), passes, "пока ошибка не ушла, проход сам не повторяется");
    service.request(Duration::from_secs(3));
    assert!(retry_in(&service) <= Duration::from_secs(3), "правка не ждёт паузы");

    remote.heal();
    service.request(Duration::ZERO);
    until("ошибка ушла", || synced(&service) && remote.text("Заметка.md").is_some());
    let passes = settled(&service);
    remote.fail(Op::Upload, "", Fault::Refused);
    device.write("Вторая.md", "текст");
    service.request(Duration::ZERO);
    failed_after(&service, passes);

    assert_eq!(retry_in(&service).as_secs().div_ceil(60), 1, "после удачного прохода паузы начинаются заново");
    finish(service);
}

#[test]
fn when_the_network_returns_the_waiting_edits_go_without_waiting_for_the_retry() {
    let (device, remote, folder) = (Device::new(), Arc::new(FakeRemote::default()), tempfile::tempdir().unwrap());
    let service = started(&device, &remote, folder.path());
    until("первый проход", || synced(&service));
    remote.fail(Op::Upload, "", Fault::Offline);
    device.write("Заметка.md", "текст");
    service.request(Duration::ZERO);
    until("проход без сети", || service.status() == SyncStatus::Offline);

    remote.heal();

    until("правка ушла, как только вернулась сеть", || remote.text("Заметка.md").is_some() && synced(&service));
    finish(service);
}
