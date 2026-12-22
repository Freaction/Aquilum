use std::path::PathBuf;

use super::*;
use crate::marks::{folder, gather, keep, own, read};
use crate::spelling::Word;

const VIDEO: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";

fn at(root: &Path, key: &str) -> Option<f64> {
    gather::<Position>(&[root.to_path_buf()]).remove(key).map(|mark| mark.value.at)
}

fn device_file(root: &Path, name: &str, json: &str) {
    let folder = folder::<Position>(root);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(name), json.replace("VIDEO", VIDEO).replace("OTHER", OTHER)).unwrap();
}

fn remember_in(root: &Path, key: &str, at: f64, now: u64) {
    remember(&[root.to_path_buf()], key, Position { at, place: None }, now);
}

fn remember(roots: &[PathBuf], key: &str, value: Position, saved: u64) {
    let mark = Mark { saved, value }.after(gather(roots).get(key));
    keep(&roots[0], "mine", Marks::from([(key.to_owned(), mark)])).unwrap();
}

#[test]
fn the_newest_mark_of_any_device_wins_and_broken_ones_are_skipped() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "aaaa1111.json", r#"{"VIDEO": {"at": 812.7, "saved": 2000}}"#);
    device_file(root, "bbbb2222.json", r#"{"VIDEO": {"at": 95.0, "saved": 1000}, "OTHER": {"at": 5.0, "saved": 9000}}"#);
    device_file(root, "cccc3333.json", "{обрыв");
    device_file(root, "dddd4444.json.tmp", r#"{"VIDEO": {"at": 1.0, "saved": 9999}}"#);
    device_file(root, "eeee5555.json", r#"{"VIDEO": {"at": -3.0, "saved": 9999}}"#);
    assert_eq!(at(root, VIDEO), Some(812.7));
    assert_eq!(at(root, "00000000000000000000000000000000"), None);
    assert_eq!(at(tempfile::tempdir().unwrap().path(), VIDEO), None, "папки ещё нет");
}

#[test]
fn a_tie_is_settled_the_same_way_on_every_device() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "aaaa1111.json", r#"{"VIDEO": {"at": 900.0, "saved": 2000}}"#);
    device_file(root, "bbbb2222.json", r#"{"VIDEO": {"at": 300.0, "saved": 2000}}"#);
    assert_eq!(at(root, VIDEO), Some(900.0));
}

#[test]
fn remembering_keeps_the_rest_outranks_a_clock_that_runs_ahead_and_drops_path_keys() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "ahead.json", r#"{"VIDEO": {"at": 812.7, "saved": 5000}}"#);
    device_file(root, "mine.json", r#"{"видео/старое.mp4": {"at": 40.0, "saved": 10}}"#);
    remember_in(root, OTHER, 30.0, 1000);
    remember(&[root.to_path_buf()], VIDEO, Position { at: 900.0, place: Some("epubcfi(/6/2)".into()) }, 1000);
    assert_eq!(at(root, VIDEO), Some(900.0), "записанное после прочитанного новее, даже если часы отстают");
    assert_eq!(at(root, OTHER), Some(30.0));
    let mine = read::<Position>(&own::<Position>(root, "mine")).unwrap();
    assert_eq!(mine.keys().collect::<Vec<_>>(), [VIDEO, OTHER], "запись старого вида по пути осталась бы мусором навсегда");
    assert_eq!(mine[VIDEO], Mark { saved: 5001, value: Position { at: 900.0, place: Some("epubcfi(/6/2)".into()) } });
    assert_eq!(read::<Position>(&own::<Position>(root, "ahead")).unwrap()[VIDEO].value.at, 812.7, "чужой файл не трогается");
}

#[test]
fn a_broken_own_file_starts_over_and_an_unreadable_one_stops_the_write() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "mine.json", "{обрыв");
    remember_in(root, VIDEO, 10.0, 1000);
    assert_eq!(at(root, VIDEO), Some(10.0));
    fs::create_dir_all(own::<Position>(root, "locked")).unwrap();
    assert!(read::<Position>(&own::<Position>(root, "locked")).is_err(), "файл не прочитался — записи об остальных файлах не затираются");
}

#[test]
fn an_impossible_position_is_not_written() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    remember_in(root, VIDEO, 12.0, 1000);
    for wrong in [f64::NAN, f64::INFINITY, -1.0] {
        remember_in(root, VIDEO, wrong, 2000);
    }
    assert_eq!(at(root, VIDEO), Some(12.0));
}

#[test]
fn the_key_follows_the_content_and_not_the_path() {
    let vault = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let path = vault.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    let book: Vec<u8> = (0..20_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let original = key(&write("Война и мир.epub", &book)).unwrap();
    assert_eq!(original.len(), KEY_LEN);
    let renamed = vault.path().join("Книги").join("война.EPUB");
    fs::create_dir_all(renamed.parent().unwrap()).unwrap();
    fs::rename(vault.path().join("Война и мир.epub"), &renamed).unwrap();
    assert_eq!(key(&renamed).unwrap(), original, "переименование и перенос потеряли бы место");
    assert_eq!(key(&write("копия.epub", &book)).unwrap(), original, "копия того же файла делит место");
    let mut head = book.clone();
    head[10] ^= 1;
    let mut tail = book.clone();
    *tail.last_mut().unwrap() ^= 1;
    let mut longer = book.clone();
    longer.push(0);
    for (name, changed) in [("начало.epub", head), ("конец.epub", tail), ("длиннее.epub", longer)] {
        assert_ne!(key(&write(name, &changed)).unwrap(), original, "{name}: другой файл получил бы чужое место");
    }
    assert_ne!(key(&write("крошка.fb2", b"<a/>")).unwrap(), key(&write("крошка2.fb2", b"<b/>")).unwrap(), "файл короче 4 КБ");
    assert!(key(&vault.path().join("нет.epub")).is_err());
}

#[test]
fn a_place_is_found_in_another_vault_of_this_device_but_written_only_here() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let roots = [here.path().to_path_buf(), there.path().to_path_buf()];
    device_file(there.path(), "phone.json", r#"{"VIDEO": {"at": 0.4, "saved": 3000, "place": "epubcfi(/6/8!/4/2)"}}"#);
    assert_eq!(gather::<Position>(&roots).remove(VIDEO).and_then(|mark| mark.value.place).as_deref(), Some("epubcfi(/6/8!/4/2)"));
    remember(&roots, VIDEO, Position { at: 0.5, place: None }, 1000);
    assert_eq!(read::<Position>(&own::<Position>(here.path(), "mine")).unwrap()[VIDEO].saved, 3001, "новая запись старше найденной в другой базе");
    assert!(!own::<Position>(there.path(), "mine").exists(), "чужая база не меняется");
}

#[test]
fn the_core_looks_into_every_vault_it_knows() {
    let directory = tempfile::tempdir().unwrap();
    let (here, there) = (directory.path().join("Здесь"), directory.path().join("Там"));
    fs::create_dir_all(&here).unwrap();
    fs::create_dir_all(&there).unwrap();
    fs::create_dir_all(directory.path().join("data")).unwrap();
    let core = Core::open(&directory.path().join("data"), std::sync::Arc::new(|_| {}));
    for root in [&here, &there] {
        core.ui_state.resolve_workspace(&root.to_string_lossy(), 1).unwrap();
    }
    core.remember_position(&there, VIDEO, 0.7, Some("epubcfi(/6/4)".into()), false).unwrap();
    assert_eq!(core.last_position(&here, VIDEO), Some((0.7, Some("epubcfi(/6/4)".into()))), "книга, перенесённая в другую базу, начала бы сначала");
    core.shutdown();
}

#[test]
fn learned_words_meet_from_all_devices_and_the_last_decision_wins() {
    let vault = tempfile::tempdir().unwrap();
    let roots = [vault.path().to_path_buf()];
    let decide = |device: &str, words: &[&str], known: bool, saved: u64| {
        let marks: Marks<Word> = gather(&roots);
        let fresh = words.iter().map(|word| ((*word).to_owned(), Mark { saved, value: Word { known } }.after(marks.get(*word)))).collect();
        keep(&roots[0], device, fresh).unwrap();
    };
    let known = || gather::<Word>(&roots).into_iter().filter(|(_, mark)| mark.value.known).map(|(word, _)| word).collect::<Vec<_>>();
    decide("laptop", &["аквилум", "вики", ""], true, 1000);
    decide("phone", &["вики", "Тест"], true, 900);
    assert_eq!(known(), ["Тест", "аквилум", "вики"], "слова двух устройств складываются, пустое не хранится");
    decide("phone", &["вики"], false, 500);
    assert_eq!(known(), ["Тест", "аквилум"], "удаление с отставшими часами новее того, что устройство видело");
    decide("laptop", &["вики"], true, 100);
    assert_eq!(known(), ["Тест", "аквилум", "вики"]);
    let before = fs::metadata(own::<Word>(&roots[0], "laptop")).unwrap().modified().unwrap();
    keep(&roots[0], "laptop", gather::<Word>(&roots).into_iter().filter(|(word, _)| word == "вики").collect()).unwrap();
    assert_eq!(fs::metadata(own::<Word>(&roots[0], "laptop")).unwrap().modified().unwrap(), before, "то же самое файл не переписывает");
}
