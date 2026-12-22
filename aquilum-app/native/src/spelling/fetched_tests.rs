use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use super::super::engines::{judged, open};
use super::*;

const RULES: &str = "SET UTF-8\n";
const WORDS: &str = "2\nпривет\nмир\n";

fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let lines: Vec<String> = BufReader::new(stream.try_clone().unwrap()).lines().map(Result::unwrap).take_while(|line| !line.is_empty()).collect();
            let (status, body, sent) = match lines[0].split(' ').nth(1).unwrap() {
                "/ru.dic" | "/rulesless.dic" => (200, WORDS, WORDS.len()),
                "/ru.aff" | "/cut.aff" | "/page.aff" => (200, RULES, RULES.len()),
                "/cut.dic" => (200, WORDS, WORDS.len() / 2),
                "/page.dic" => (200, "0\n", 2),
                _ => (404, "нет", 6),
            };
            let _ = write!(stream, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(&body.as_bytes()[..sent]);
        }
    });
    url
}

#[test]
fn a_keyboard_language_finds_its_dictionary() {
    let cases = [
        ("ru", Some("ru")),
        ("ru-RU", Some("ru")),
        ("ru-KZ", Some("ru")),
        ("en", Some("en")),
        ("en-US", Some("en")),
        ("en-GB", Some("en-GB")),
        ("en-AU", Some("en-AU")),
        ("de-DE", Some("de")),
        ("de-AT", Some("de-AT")),
        ("pt-BR", Some("pt")),
        ("pt-PT", Some("pt-PT")),
        ("es-419", Some("es")),
        ("es-MX", Some("es-MX")),
        ("sr-RS", Some("sr")),
        ("sr-Latn-RS", Some("sr-Latn")),
        ("uk-UA", Some("uk")),
        ("nb-NO", Some("nb")),
        ("sv-FI", Some("sv-FI")),
        ("ruq", None),
        ("en-", Some("en")),
        ("be-BY", Some("be")),
        ("kk-KZ", None),
        ("tr-TR", None),
        ("ja-JP", None),
        ("und", None),
        ("", None),
    ];
    for (language, name) in cases {
        assert_eq!(published(language).map(|(name, _)| name), name, "{language}");
    }
    let sources = ["ru-RU", "be", "sr-Latn-RS"].map(|language| published(language).unwrap().1);
    assert!(sources[0].ends_with("/ru_RU") && sources[1].ends_with("/be-official") && sources[2].ends_with("/sr-Latn/index"), "{sources:?}");
}

#[test]
fn a_dictionary_arrives_whole_or_not_at_all() {
    let (data, source) = (crate::test_dir::tempdir(), serve());
    let folder = data.path().join("spelling");
    let row = || listed(&folder, &["ru-RU".to_owned(), "ja-JP".to_owned()]);
    assert_eq!(row().iter().map(|one| (one.id(), one.awaited(), one.uploaded())).collect::<Vec<_>>(), [("system/ru".to_owned(), true, false)]);
    for name in ["нет", "rulesless", "cut", "page"] {
        assert!(load(&format!("{source}/{name}"), &folder, name).is_err(), "{name} принят");
        assert!(!folder.exists(), "{name}: остались файлы");
    }
    assert!(load("http://127.0.0.1:1/ru", &folder, "ru").is_err(), "без связи");
    assert!(row()[0].awaited());

    load(&format!("{source}/ru"), &folder, "ru").unwrap();
    assert!(!row()[0].awaited());
    assert_eq!(row(), row(), "нетронутый словарь не открывается заново");
    let mut sources: Vec<_> = row().iter().filter_map(open).collect();
    assert_eq!(judged(&mut sources, &["Привет", "првиет", "hello"]), [true.into(), false.into(), true.into()]);
}
