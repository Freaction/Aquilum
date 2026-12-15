use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::release::{ENDPOINT, PUBLIC_KEY, Release, newer, target, verify};
use super::{Status, Updater};

#[test]
fn versions_compare_numerically() {
    assert!(newer("0.2.10", "0.2.9"));
    assert!(newer("v0.3.0", "0.2.6"));
    assert!(!newer("0.2.6", "0.2.6"));
    assert!(!newer("0.2.5", "0.2.6"));
    assert!(!newer("0.3.16", "0.3.16"));
    assert!(newer("0.3.17", "0.3.16"));
    assert!(!newer("0.3.16-beta.1", "0.3.16"));
    assert!(newer("1.0.0", "0.9.9"));
}

#[test]
fn the_build_asked_for_matches_the_processor_and_not_the_running_copy() {
    let published = ["windows-x86_64", "windows-aarch64", "darwin-x86_64", "darwin-aarch64", "linux-x86_64", "android-aarch64", "android-armv7"];
    let target = target().unwrap();
    assert!(published.contains(&target.as_str()), "{target}");
    let processor = std::env::var("PROCESSOR_ARCHITEW6432").or_else(|_| std::env::var("PROCESSOR_ARCHITECTURE")).unwrap_or_default();
    if cfg!(windows) { assert_eq!(target.ends_with("aarch64"), processor == "ARM64", "{target} {processor}"); }
}

#[test]
fn circuit_breaker_stops_loop_and_requires_manual_download() {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = dir.path().to_path_buf();
    let woke = Arc::new(AtomicBool::new(false));
    let wake: Arc<dyn Fn() + Send + Sync> = {
        let woke = Arc::clone(&woke);
        Arc::new(move || woke.store(true, Ordering::SeqCst))
    };

    let u1 = Updater::new(data_dir.clone(), Arc::clone(&wake));
    assert_eq!(u1.status(), Status::Idle);

    u1.record_attempt("99.0.0", "https://github.com/Freaction/Aquilum/releases/download/v99.0.0/setup.exe");

    let u2 = Updater::new(data_dir.clone(), Arc::clone(&wake));
    assert_eq!(u2.status(), Status::Idle);

    u2.record_attempt("99.0.0", "https://github.com/Freaction/Aquilum/releases/download/v99.0.0/setup.exe");

    let u3 = Updater::new(data_dir.clone(), Arc::clone(&wake));
    let status = u3.status();
    assert_eq!(
        status,
        Status::ManualRequired {
            version: "99.0.0".into(),
            url: "https://github.com/Freaction/Aquilum/releases/download/v99.0.0/setup.exe".into(),
        }
    );

    u3.install();
    assert_eq!(
        u3.status(),
        Status::ManualRequired {
            version: "99.0.0".into(),
            url: "https://github.com/Freaction/Aquilum/releases/download/v99.0.0/setup.exe".into(),
        }
    );
    assert_eq!(u3.take_ready(), None);

    super::Attempt::record(&data_dir, env!("CARGO_PKG_VERSION"), "https://example.com");
    let u4 = Updater::new(data_dir.clone(), Arc::clone(&wake));
    assert_eq!(u4.status(), Status::Idle);
    assert!(super::Attempt::load(&data_dir).is_none());
}

#[cfg(target_os = "android")]
#[test]
fn android_asks_before_updating() {
    assert!(super::apply::supported() && super::available() && super::ASKS);
}

#[test]
fn manual_required_settings_row_shows_download_button() {
    use crate::ui::settings::schema::{Action, Control, update_row};

    let status = Status::ManualRequired {
        version: "0.3.17".into(),
        url: "https://example.com/download".into(),
    };
    let row = update_row(&status);
    assert!(row.description.is_some());
    if let Control::Buttons(buttons) = row.control {
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0].action, Action::OpenUrl("https://example.com/download".into()));
    } else {
        panic!("ожидалась кнопка ручного скачивания");
    }
}

#[test]
#[ignore]
fn verifies_real_release_signature() {
    let manifest: serde_json::Value = serde_json::from_reader(aquilum_core::web_agent::web_agent("updates").get(ENDPOINT).call().unwrap().into_reader()).unwrap();
    let platform = &manifest["platforms"]["windows-x86_64"];
    let mut data = Vec::new();
    std::io::Read::read_to_end(&mut aquilum_core::web_agent::web_agent("updates").get(platform["url"].as_str().unwrap()).call().unwrap().into_reader(), &mut data).unwrap();
    verify(&data, platform["signature"].as_str().unwrap(), PUBLIC_KEY).unwrap();
    data[100] ^= 1;
    assert!(verify(&data, platform["signature"].as_str().unwrap(), PUBLIC_KEY).is_err());
}

#[test]
fn a_fast_download_wakes_the_window_once_per_percent_not_per_chunk() {
    use std::io::{Read, Write};
    use std::sync::atomic::AtomicUsize;
    const SIZE: usize = 16 * 1024 * 1024;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/Aquilum.exe", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut head = [0u8; 4096];
        let _ = stream.read(&mut head).unwrap();
        stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {SIZE}\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
        stream.write_all(&vec![7u8; SIZE]).unwrap();
    });
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&wakes);
    let updater = Updater::new(tempfile::tempdir().unwrap().keep(), Arc::new(move || {
        counted.fetch_add(1, Ordering::Relaxed);
    }));
    let release = Release { version: "9.9.9".into(), url, signature: String::new() };
    assert!(updater.download(&release).is_err(), "без подписи файл не принимается");
    server.join().unwrap();
    let woken = wakes.load(Ordering::Relaxed);
    assert!(woken <= 102, "окно разбужено {woken} раз за 16 МБ: перерисовка не успевает, плашка стоит на первом кадре");
}
