use std::path::{Path, PathBuf};
use std::time::SystemTime;

use aquilum_core::spelling::folder;

use super::dictionaries::{import, list};
use super::engines::open;
use super::*;

const RULES: &str = "SET UTF-8\nTRY оеаинтсрвлкмдпу\n";
const WORDS: &str = "5\nпривет\nмир\nкто\nhello\nworld\n";

fn stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut data, mut central) = (Vec::new(), Vec::new());
    for (name, bytes) in entries {
        let (at, size) = (data.len() as u32, (bytes.len() as u32).to_le_bytes());
        let sizes = [&[0; 8][..], &size, &size, &(name.len() as u16).to_le_bytes(), &[0; 2]].concat();
        data.extend([&0x0403_4b50_u32.to_le_bytes()[..], &[0; 10], &sizes[4..], name.as_bytes(), bytes].concat());
        central.extend([&0x0201_4b50_u32.to_le_bytes()[..], &[0; 8], &sizes, &[0; 10], &at.to_le_bytes(), name.as_bytes()].concat());
    }
    let (start, count) = ((data.len() as u32).to_le_bytes(), (entries.len() as u16).to_le_bytes());
    [&data[..], &central, &0x0605_4b50_u32.to_le_bytes(), &[0; 4], &count, &count, &(central.len() as u32).to_le_bytes(), &start, &[0; 2]].concat()
}

fn names(folder: &Path) -> Vec<(String, Option<&'static str>)> {
    list(&[folder.to_owned()]).into_iter().map(|listed| (listed.name.clone(), listed.missing())).collect()
}

fn put(folder: &Path, files: &[(&str, &[u8])]) {
    for (name, bytes) in files {
        std::fs::write(folder.join(name), bytes).unwrap();
    }
}

#[test]
fn dictionaries_come_from_archives_and_files_in_any_encoding() {
    let data = crate::test_dir::tempdir();
    let (folder, shelf) = (data.path().join("dictionaries"), data.path().join("shelf"));
    std::fs::create_dir(&shelf).unwrap();
    assert_eq!(names(&folder), []);
    let cyrillic = [&b"2\n"[..], &[0xec, 0xe8, 0xf0], b"\n", &[0xe4, 0xee, 0xec], b"\n"].concat();
    let oxt = stored(&[("description.xml", b"<x/>"), ("dict/ru_RU.aff", RULES.as_bytes()), ("dict/ru_RU.dic", WORDS.as_bytes()), ("dict/hyph_ru_RU.dic", b"UTF-8\n"), ("th_ru_RU.dic", b"x")]);
    put(&shelf, &[
        ("ru.oxt", &oxt),
        ("old.aff", b"SET microsoft-cp1251\r\n"),
        ("old.dic", &cyrillic),
        ("bare.dic", "слово\nдело".as_bytes()),
        ("Late.AFF", RULES.as_bytes()),
        ("empty.zip", &stored(&[("readme.txt", b"no")])),
        ("broken.oxt", b"not a zip"),
        ("bad.dic", b"0\n"),
    ]);
    for file in ["ru.oxt", "old.dic", "bare.dic", "Late.AFF"] {
        assert_eq!(import(&folder, &shelf.join(file)), Ok(()), "{file}");
    }
    assert_eq!(names(&folder), [("Late".into(), Some("dic")), ("bare".into(), Some("aff")), ("old".into(), None), ("ru_RU".into(), None)]);
    let mut sources: Vec<Source> = list(&[folder.clone()]).iter().filter(|listed| listed.missing() != Some("dic")).filter_map(open).collect();
    assert_eq!(sources.len(), 3, "загружены все словари, у которых есть слова");
    for (word, known) in [("привет", true), ("Привет", true), ("дом", true), ("мир", true), ("слово", true), ("приввет", false), ("hello", true), ("helo", false)] {
        assert_eq!(judged(&mut sources, &[word]), [known.into()], "{word}");
    }
    for (file, part) in [("empty.zip", "empty.zip"), ("broken.oxt", "broken.oxt"), ("bad.dic", "bad.dic"), ("нет.dic", "нет.dic")] {
        assert!(import(&folder, &shelf.join(file)).is_err_and(|error| error.contains(part)), "{file} принят");
    }
    assert_eq!(names(&folder).len(), 4, "неудачная загрузка оставила файлы");
}

#[test]
fn an_archive_cannot_write_outside_the_folder() {
    let data = crate::test_dir::tempdir();
    let folder = data.path().join("inner").join("dictionaries");
    let archive = data.path().join("evil.zip");
    std::fs::write(&archive, stored(&[("../../evil.dic", WORDS.as_bytes()), ("..\\..\\worse.dic", WORDS.as_bytes())])).unwrap();
    import(&folder, &archive).unwrap();
    assert_eq!(names(&folder), [("evil".into(), Some("aff")), ("worse".into(), Some("aff"))]);
    assert!(!data.path().join("evil.dic").exists());
}

fn shelf(files: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf, Arc<Core>) {
    let data = crate::test_dir::tempdir();
    let root = data.path().join("База");
    std::fs::create_dir_all(folder(&root)).unwrap();
    put(&folder(&root), files);
    let core = Core::open(data.path(), Arc::new(|_| {}));
    core.ui_state.resolve_workspace(&root.to_string_lossy(), 1).unwrap();
    (data, root, core)
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|&word| word.to_owned()).collect()
}

#[test]
fn learned_words_are_known_at_once_and_reach_the_other_devices() {
    let (_data, root, core) = shelf(&[("ru_RU.aff", RULES.as_bytes()), ("ru_RU.dic", WORDS.as_bytes())]);
    let spelling = Spelling::new(Arc::clone(&core), Arc::new(|| {}));
    assert!(spelling.knows("мир"));
    assert!(spelling.knows("кто-мир"), "части через дефис проверяются отдельно");
    assert!(!spelling.knows("кто-мирр"));
    assert!(!spelling.knows("приввет"));
    assert_eq!(spelling.guesses("приввет"), ["привет"]);
    spelling.learn(&root, Vec::new(), strings(&["Аквилум", "ёлка-иголка", "h2o/x", "iPhone"]));
    for (word, known) in [("аквилум", true), ("АКВИЛУМ", true), ("ёлка-иголка", true), ("ёлка", false), ("аквилумы", false)] {
        assert_eq!(spelling.learned(word), known, "{word}");
    }
    assert!(!spelling.refresh().1, "перечитывание своей же записи ничего не меняет");
    crate::disk::wait();
    assert!(!spelling.refresh().1);
    let after = Spelling::new(Arc::clone(&core), Arc::new(|| {}));
    assert!(after.refresh().1);
    assert_eq!(after.words(), ["h2o/x", "iPhone", "Аквилум", "ёлка-иголка"], "после перезапуска слова на месте и по алфавиту");

    let other = Marks::from([("вики".to_owned(), Mark { saved: 1, value: Word { known: true } })]);
    std::fs::write(folder(&root).join("phone.json"), serde_json::to_vec(&other).unwrap()).unwrap();
    assert!(spelling.refresh().1 && spelling.learned("вики"));
    spelling.learn(&root, strings(&["Аквилум", "iPhone"]), strings(&["iPhone", "Мирр"]));
    assert_eq!(spelling.words(), ["h2o/x", "iPhone", "вики", "ёлка-иголка", "Мирр"], "правка списка не трогает слова, которых в нём не было видно");
    spelling.learn(&root, strings(&["вики"]), Vec::new());
    crate::disk::wait();
    assert!(!spelling.refresh().1 && !spelling.learned("вики"), "удалённое слово вернулось из файла другого устройства");
}

#[test]
fn dictionaries_switch_reload_and_go_away() {
    let (data, root, core) = shelf(&[("ru_RU.aff", RULES.as_bytes()), ("ru_RU.dic", WORDS.as_bytes()), ("half.aff", RULES.as_bytes())]);
    let spelling = Spelling::new(Arc::clone(&core), Arc::new(|| {}));
    let set = |change: &dyn Fn(&mut aquilum_core::settings::models::SpellingSettings)| {
        let mut config = core.settings.get_config();
        change(&mut config.spelling);
        core.settings.update_config(config).unwrap();
        spelling.refresh()
    };
    let (listed, changed) = spelling.refresh();
    assert_eq!(listed.iter().map(|one| (one.title(), one.on, one.missing())).collect::<Vec<_>>(), [("half".into(), true, Some("dic")), ("Русский".into(), true, None)]);
    assert!(changed && !spelling.refresh().1, "второй раз тот же словарь не открывается");
    assert!(!spelling.knows("приввет"));
    spelling.rest();
    assert!(!spelling.refresh().1, "после сворачивания слова проверяются заново");
    assert!(spelling.knows("привет") && !spelling.knows("приввет"));
    let (listed, changed) = set(&|settings| settings.dictionaries = [("ru_RU".to_owned(), false)].into());
    assert!(changed && !listed[1].on);
    assert!(spelling.knows("приввет"), "выключенный словарь не проверяет");
    set(&|settings| settings.dictionaries.clear());
    assert!(!spelling.knows("приввет"));
    set(&|settings| settings.check = false);
    assert!(spelling.knows("приввет"));
    set(&|settings| settings.check = true);

    let newer = data.path().join("ru_RU.dic");
    std::fs::write(&newer, "1\nприввет\n").unwrap();
    std::fs::File::options().write(true).open(folder(&root).join("ru_RU.dic")).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
    spelling.import(&root, &newer).unwrap();
    assert!(spelling.refresh().1);
    assert!(spelling.knows("приввет"), "заново загруженный словарь заменил прежний");
    assert!(!spelling.knows("мир"));

    spelling.remove("ru_RU");
    assert!(spelling.refresh().1);
    assert!(spelling.knows("мирр"), "после удаления словаря проверять нечем");
    assert_eq!(names(&folder(&root)), [("half".into(), Some("dic"))]);
}

#[test]
fn the_same_dictionary_in_two_vaults_is_one_row() {
    let (data, _root, core) = shelf(&[("ru.aff", RULES.as_bytes())]);
    let second = data.path().join("Вторая");
    std::fs::create_dir_all(folder(&second)).unwrap();
    put(&folder(&second), &[("ru.aff", RULES.as_bytes()), ("ru.dic", WORDS.as_bytes())]);
    core.ui_state.resolve_workspace(&second.to_string_lossy(), 2).unwrap();
    let spelling = Spelling::new(Arc::clone(&core), Arc::new(|| {}));
    assert_eq!(spelling.refresh().0.iter().map(|one| (one.name.as_str(), one.missing())).collect::<Vec<_>>(), [("ru", None)], "из двух баз берётся полный словарь");
    assert!(!spelling.knows("приввет"));
    spelling.remove("ru");
    assert_eq!(spelling.refresh().0, [], "удаление убирает словарь из всех баз");
}
