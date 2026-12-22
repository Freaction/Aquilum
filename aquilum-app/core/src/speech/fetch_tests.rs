use super::super::store::Failure;
use super::{fetch, part};
use crate::web_agent::agent;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SIZE: usize = 300_000;

#[derive(Clone, Copy, PartialEq)]
enum Server {
    Honest,
    Whole,
    Breaks(usize),
    Dead,
}

fn body() -> Vec<u8> {
    (0..SIZE).map(|at| (at * 31 % 251) as u8).collect()
}

fn serve(server: Server) -> (String, Arc<Mutex<Vec<usize>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model.ort", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let lines: Vec<String> = BufReader::new(stream.try_clone().unwrap()).lines().map(Result::unwrap).take_while(|line| !line.is_empty()).collect();
            let from = lines.iter().find_map(|line| line.to_lowercase().strip_prefix("range: bytes=")?.trim_end_matches('-').parse().ok()).unwrap_or(0);
            log.lock().unwrap().push(from);
            let (status, from) = if from > 0 && server != Server::Whole { ("206 Partial Content", from) } else { ("200 OK", 0) };
            let rest = &body()[from..];
            let sent = match server {
                Server::Breaks(after) => after.min(rest.len()),
                Server::Dead => 0,
                _ => rest.len(),
            };
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", rest.len());
            let _ = stream.write_all(&rest[..sent]);
        }
    });
    (url, asked)
}

#[test]
fn a_download_goes_on_from_where_it_stopped() {
    let whole = body();
    let sha: String = Sha256::digest(&whole).iter().map(|byte| format!("{byte:02x}")).collect();
    let spoiled = vec![9_u8; 120_000];
    let longer = [whole.as_slice(), &[1, 2, 3]].concat();
    let cases: [(&str, Option<&[u8]>, Server, &[usize], bool); 11] = [
        ("с нуля", None, Server::Honest, &[0], true),
        ("пустой остаток", Some(&[]), Server::Honest, &[0], true),
        ("один байт", Some(&whole[..1]), Server::Honest, &[1], true),
        ("половина", Some(&whole[..SIZE / 2]), Server::Honest, &[SIZE / 2], true),
        ("без последнего байта", Some(&whole[..SIZE - 1]), Server::Honest, &[SIZE - 1], true),
        ("докачано, но не переименовано", Some(&whole), Server::Honest, &[], true),
        ("остаток длиннее файла", Some(&longer), Server::Honest, &[0], true),
        ("остаток от другой версии", Some(&spoiled), Server::Honest, &[120_000, 0], true),
        ("сервер не умеет продолжать", Some(&whole[..1_000]), Server::Whole, &[1_000], true),
        ("связь рвётся", None, Server::Breaks(100_000), &[0, 100_000, 200_000], true),
        ("связи нет", Some(&whole[..1_000]), Server::Dead, &[1_000], false),
    ];
    for (name, left, server, requests, done) in cases {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("model.ort");
        if let Some(left) = left { fs::write(part(&target), left).unwrap(); }
        let (url, asked) = serve(server);
        let mut shown = Vec::new();
        let result = fetch(&agent("test", Duration::from_secs(5)), &url, &target, &sha, SIZE as u64, &mut |at| shown.push(at), &AtomicBool::new(false));
        assert_eq!(*asked.lock().unwrap(), requests, "{name}");
        assert_eq!(result.is_ok(), done, "{name}: {result:?}");
        if done {
            assert_eq!(fs::read(&target).unwrap(), whole, "{name}");
            assert_eq!(shown.last(), Some(&(SIZE as u64)), "{name}");
            assert!(!part(&target).exists(), "{name}");
        } else {
            assert!(matches!(result, Err(Failure::Network(_))), "{name}");
            assert_eq!(fs::read(part(&target)).unwrap(), left.unwrap(), "{name}: скачанное потеряно");
        }
    }
}

#[test]
fn a_stopped_download_keeps_its_bytes_and_a_wrong_file_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("model.ort");
    let (url, _) = serve(Server::Honest);
    let (agent, cancel) = (agent("test", Duration::from_secs(5)), AtomicBool::new(false));
    let stopped = fetch(&agent, &url, &target, "", SIZE as u64, &mut |at| cancel.store(at > 100_000, Ordering::Relaxed), &cancel);
    assert!(matches!(stopped, Err(Failure::Cancelled)));
    let kept = fs::read(part(&target)).unwrap();
    assert!(kept.len() > 100_000 && body().starts_with(&kept));
    let wrong = fetch(&agent, &url, &target, "0000", SIZE as u64, &mut |_| {}, &AtomicBool::new(false));
    assert!(matches!(wrong, Err(Failure::Corrupt(_))));
    assert!(!part(&target).exists() && !target.exists());
}
