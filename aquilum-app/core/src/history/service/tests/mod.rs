use super::{Change, HistoryService, NoteWrite};
use crate::files::document::hash_bytes;
use crate::history::delta::Region;
use crate::history::milestone::Source;
use crate::history::rebuild::rebuild;
use crate::text::content::collect;
use crate::history::store::{history_dir, versions};
use std::fs;
use std::path::{Path, PathBuf};

mod moves;
mod read;
mod revert;

struct Fixture {
    data: PathBuf,
    vault: PathBuf,
    _directory: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = crate::search::paths::canonical_path(directory.path());
        let vault = root.join("vault");
        fs::create_dir_all(&vault).unwrap();
        Self {
            data: root.join("data"),
            vault,
            _directory: directory,
        }
    }

    fn roots(&self) -> Vec<PathBuf> {
        vec![self.vault.clone()]
    }

    fn service(&self) -> HistoryService {
        HistoryService::new(&self.data)
    }

    fn save(&self, history: &HistoryService, note: &Path, text: &str, source: Source) {
        let original = history.original(&|| self.roots(), note);
        fs::create_dir_all(note.parent().unwrap()).unwrap();
        fs::write(note, text).unwrap();
        let hash = crate::files::document::hash_bytes(text.as_bytes());
        history.saved(&|| self.roots(), note, NoteWrite { text: &text, hash: &hash, source, name: None, change: None, original });
    }

    fn history_of(&self, relative: &str) -> PathBuf {
        history_dir(&self.vault, Path::new(relative))
    }
}

fn texts(dir: &Path) -> Vec<(String, Source)> {
    versions(dir)
        .into_iter()
        .map(|version| (text_of(dir, &version.id), version.source))
        .collect()
}

fn text_of(dir: &Path, id: &str) -> String {
    collect(&rebuild(dir, id).unwrap())
}

#[test]
fn an_old_edit_is_not_remembered_for_the_whole_session() {
    let fixture = Fixture::new();
    let history = fixture.service();
    let now = std::time::SystemTime::now();
    let ago = |seconds| now.checked_sub(std::time::Duration::from_secs(seconds));
    history.lock().notes.extend([("старая".to_owned(), ago(3600)), ("недавняя".to_owned(), ago(5)), ("пустая".to_owned(), None)]);
    fixture.save(&history, &fixture.vault.join("a.md"), "текст", Source::Me);
    let mut kept = history.lock().notes.keys().filter(|key| !key.ends_with("a.md")).cloned().collect::<Vec<_>>();
    kept.sort();
    assert_eq!(kept, ["недавняя"]);
}

fn write<'a>(text: &'a &'a str, source: Source, hash: &'a str, name: Option<&'a str>) -> NoteWrite<'a> {
    NoteWrite { text, hash, source, name, change: None, original: None }
}

#[test]
fn typing_creates_baseline_and_coalesces_subsequent_typing() {
    let fixture = Fixture::new();
    let history = fixture.service();
    let note = fixture.vault.join("Идея.md");
    fs::write(&note, "было").unwrap();

    fixture.save(&history, &note, "было и", Source::Me);
    fixture.save(&history, &note, "было и стало", Source::Me);

    assert_eq!(
        texts(&fixture.history_of("Идея.md")),
        [("было".to_owned(), Source::Start), ("было и стало".to_owned(), Source::Me)]
    );
}

#[test]
fn every_agent_edit_becomes_a_version() {
    let fixture = Fixture::new();
    let history = fixture.service();
    let note = fixture.vault.join("Агент.md");

    fixture.save(&history, &note, "от агента", Source::Agent);
    fixture.save(&history, &note, "от агента и снова", Source::Agent);

    assert_eq!(
        texts(&fixture.history_of("Агент.md")),
        [("от агента".to_owned(), Source::Agent), ("от агента и снова".to_owned(), Source::Agent)]
    );
}

#[test]
fn a_restart_keeps_what_was_on_disk_as_the_starting_text() {
    let fixture = Fixture::new();
    let note = fixture.vault.join("Заметка.md");
    let first = fixture.service();
    fixture.save(&first, &note, "первая", Source::Agent);
    fixture.save(&first, &note, "до закрытия", Source::Agent);

    fs::write(&note, "правка снаружи").unwrap();
    let second = fixture.service();
    fixture.save(&second, &note, "правка снаружи и моя", Source::Me);

    assert_eq!(
        texts(&fixture.history_of("Заметка.md")),
        [
            ("первая".to_owned(), Source::Agent),
            ("до закрытия".to_owned(), Source::Agent),
            ("правка снаружи и моя".to_owned(), Source::Me)
        ]
    );
}

#[test]
fn the_device_id_is_kept_between_launches() {
    let fixture = Fixture::new();
    let first = fixture.service();
    let second = fixture.service();
    assert_eq!(first.device, second.device);
    assert_eq!(first.device.len(), 8);
}

#[test]
fn edits_at_both_ends_keep_the_version_small() {
    let fixture = Fixture::new();
    let history = fixture.service();
    let note = fixture.vault.join("Большая.md");
    let body = "строка текста
".repeat(20_000);
    fs::write(&note, &body).unwrap();
    let first = format!("{body}конец");
    fixture.save(&history, &note, &first, Source::Me);
    let last = format!("Начало {first}!");
    let regions = vec![Region { from: 0, to: 0, len: "Начало ".len() }, Region { from: first.len(), to: first.len(), len: 1 }];
    let (hash, base) = (hash_bytes(last.as_bytes()), hash_bytes(first.as_bytes()));
    fs::write(&note, &last).unwrap();
    let change = Some(Change { regions, base: &base });
    history.saved(&|| fixture.roots(), &note, NoteWrite { text: &last.as_str(), hash: &hash, source: Source::Me, name: None, change, original: None });
    let dir = fixture.history_of("Большая.md");
    let deltas: u64 = versions(&dir).iter().filter(|version| version.id.ends_with(".delta")).map(|version| fs::metadata(dir.join(&version.id)).unwrap().len()).sum();
    assert!(deltas < 4096, "правки в начале и в конце записали {deltas} байт");
    assert_eq!(texts(&dir).last().map(|(text, _)| text.clone()), Some(last));
}

#[test]
fn crlf_text_is_stored_exactly_and_saving_it_again_adds_no_version() {
    let fixture = Fixture::new();
    let history = fixture.service();
    let note = fixture.vault.join("Windows.md");
    fixture.save(&history, &note, "первая\r\nвторая\r\n", Source::Agent);
    fixture.save(&history, &note, "первая\r\nвторая\r\n", Source::Agent);
    fixture.save(&history, &note, "первая\r\nвторая\r\nтретья\r\n", Source::Agent);
    assert_eq!(
        texts(&fixture.history_of("Windows.md")),
        [("первая\r\nвторая\r\n".to_owned(), Source::Agent), ("первая\r\nвторая\r\nтретья\r\n".to_owned(), Source::Agent)]
    );
}

#[test]
fn a_note_of_a_base_nested_in_another_keeps_its_history_in_the_nested_base() {
    let fixture = Fixture::new();
    let history = fixture.service();
    let nested = fixture.vault.join("Вложенная");
    let note = nested.join("Идея.md");
    let roots = || vec![fixture.vault.clone(), nested.clone()];
    fs::create_dir_all(&nested).unwrap();
    fs::write(&note, "было").unwrap();
    let original = history.original(&roots, &note);
    fs::write(&note, "стало").unwrap();
    let hash = hash_bytes("стало".as_bytes());
    history.saved(&roots, &note, NoteWrite { text: &"стало", hash: &hash, source: Source::Me, name: None, change: None, original });

    assert_eq!(texts(&history_dir(&nested, Path::new("Идея.md"))).last().map(|(text, _)| text.clone()), Some("стало".to_owned()));
    assert!(!fixture.history_of("Вложенная/Идея.md").exists(), "история ушла бы во внешнюю базу");
}
