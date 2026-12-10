use super::super::Elsewhere;
use crate::app_core::{Core, CoreEvent};
use crate::files::gate;
use crate::search::paths::canonical_path;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

struct Bases {
    core: Arc<Core>,
    home: PathBuf,
    work: PathBuf,
    ids: Vec<Uuid>,
    root: PathBuf,
    _directory: tempfile::TempDir,
}

impl Drop for Bases {
    fn drop(&mut self) {
        self.core.shutdown();
    }
}

impl Bases {
    fn write(&self, path: &Path, text: &str) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        path.to_path_buf()
    }

    fn read(&self, path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }
}

fn bases() -> Bases {
    let directory = tempfile::tempdir().unwrap();
    let root = canonical_path(directory.path());
    let (home, work) = (root.join("Личная"), root.join("Работа"));
    for base in [&home, &work, &root.join("data")] {
        fs::create_dir_all(base).unwrap();
    }
    let core = Core::open(&root.join("data"), Arc::new(|_: CoreEvent| {}));
    let ids = [&home, &work].iter().map(|base| core.ui_state.resolve_workspace(&base.to_string_lossy(), 0).unwrap()).collect();
    Bases { core, home, work, ids, root, _directory: directory }
}

#[test]
fn a_base_whose_folder_is_gone_is_neither_a_target_nor_a_twin() {
    let b = bases();
    let twin = b.root.join("Флешка/Работа");
    b.write(&twin.join("Отчёт.md"), "");
    b.core.ui_state.resolve_workspace(&twin.to_string_lossy(), 0).unwrap();
    assert_eq!(b.core.elsewhere("Работа:Отчёт"), Some(Elsewhere::Twins("Работа")));

    fs::remove_dir_all(&twin).unwrap();

    assert_eq!(b.core.elsewhere("Работа:Отчёт"), Some(Elsewhere::Base(b.work.clone(), "Отчёт")));
    assert_eq!(b.core.elsewhere("Флешка/Работа:Отчёт"), Some(Elsewhere::Unknown("Флешка/Работа")));
    assert!(!b.core.bases().contains(&twin));
}

#[test]
fn renaming_a_note_follows_it_from_every_base_that_names_its_base() {
    let b = bases();
    let report = b.write(&b.work.join("Отчёт.md"), "[[Работа:Отчёт#Раздел]]\n\n# Раздел\n");
    let mine = b.write(&b.work.join("Заметка.md"), "[[Работа:Отчёт]]");
    let theirs = b.write(&b.home.join("Заметка.md"), "[[Работа:Отчёт]] и [[работа:Отчёт#Раздел|подпись]], а своя [[Отчёт]]\n");
    let namesake = b.write(&b.home.join("Отчёт.md"), "[[Личная:Отчёт]]");

    let result = gate::rename(&b.core, &report, &b.work.join("Итоги.md")).unwrap();

    assert_eq!(b.read(&b.work.join("Итоги.md")), "[[Работа:Итоги#Раздел]]\n\n# Раздел\n");
    assert_eq!(b.read(&mine), "[[Работа:Итоги]]");
    assert_eq!(b.read(&theirs), "[[Работа:Итоги]] и [[работа:Итоги#Раздел|подпись]], а своя [[Отчёт]]\n");
    assert_eq!(b.read(&namesake), "[[Личная:Отчёт]]", "одноимённая заметка другой базы не задета");
    let mut updated = result.updated_paths.iter().map(|path| canonical_path(path)).collect::<Vec<_>>();
    updated.sort();
    let mut expected = vec![canonical_path(&b.work.join("Итоги.md")), mine, theirs];
    expected.sort();
    assert_eq!(updated, expected);
}

#[test]
fn only_links_that_reach_the_renamed_note_change_when_its_title_is_shared() {
    let b = bases();
    b.write(&b.work.join("Отчёт.md"), "");
    let deep = b.write(&b.work.join("Архив/Отчёт.md"), "");
    let source = b.write(&b.home.join("Заметка.md"), "[[Работа:Отчёт]] [[Работа:Архив/Отчёт]] [[Нет:Отчёт]]");

    gate::rename(&b.core, &deep, &b.work.join("Архив/Старый отчёт.md")).unwrap();

    assert_eq!(b.read(&source), "[[Работа:Отчёт]] [[Работа:Архив/Старый отчёт]] [[Нет:Отчёт]]");
}

#[test]
fn a_twin_base_name_is_left_alone_on_a_note_rename() {
    let b = bases();
    let twin = b.root.join("Архив/Работа");
    b.write(&twin.join("Отчёт.md"), "");
    b.core.ui_state.resolve_workspace(&twin.to_string_lossy(), 0).unwrap();
    let report = b.write(&b.work.join("Отчёт.md"), "");
    let source = b.write(&b.home.join("Заметка.md"), "[[Работа:Отчёт]] [[Архив/Работа:Отчёт]]");

    gate::rename(&b.core, &report, &b.work.join("Итоги.md")).unwrap();

    assert_eq!(b.read(&source), "[[Работа:Отчёт]] [[Архив/Работа:Отчёт]]");
}

#[test]
fn renaming_a_base_renames_it_in_links_everywhere_and_in_the_list() {
    let b = bases();
    let source = b.write(&b.home.join("Заметка.md"), "[[Работа:Отчёт]] и [[работа:Отчёт#Раздел|подпись]] и [[Личная:Заметка]]");
    b.write(&b.work.join("Отчёт.md"), "[[Работа:Отчёт#Раздел]] [[Личная:Заметка]]");
    let renamed = b.root.join("Проекты");

    let rewritten = gate::rename_base(&b.core, b.ids[1], &b.work, &renamed).unwrap();

    assert!(!b.work.exists() && renamed.is_dir());
    assert_eq!(b.read(&source), "[[Проекты:Отчёт]] и [[Проекты:Отчёт#Раздел|подпись]] и [[Личная:Заметка]]");
    assert_eq!(b.read(&renamed.join("Отчёт.md")), "[[Проекты:Отчёт#Раздел]] [[Личная:Заметка]]");
    assert_eq!(rewritten.len(), 2);
    assert!(b.core.known_roots().contains(&renamed));
    assert!(!b.core.known_roots().contains(&b.work));
    assert_eq!(b.core.resolve_wiki_link(&b.home, &source, "Проекты:Отчёт"), Some(renamed.join("Отчёт.md")));
}

#[test]
fn a_base_rename_onto_a_taken_name_changes_nothing() {
    let b = bases();
    let source = b.write(&b.home.join("Заметка.md"), "[[Работа:Отчёт]]");
    let taken = b.root.join("Проекты");
    fs::create_dir_all(&taken).unwrap();

    assert!(gate::rename_base(&b.core, b.ids[1], &b.work, &taken).is_err());

    assert!(b.work.is_dir());
    assert_eq!(b.read(&source), "[[Работа:Отчёт]]");
    assert!(b.core.known_roots().contains(&b.work));
}

#[test]
fn a_base_rename_that_only_changes_the_case_leaves_links_as_written() {
    let b = bases();
    let source = b.write(&b.home.join("Заметка.md"), "[[Работа:Отчёт]]");
    let lower = b.root.join("работа");

    assert_eq!(gate::rename_base(&b.core, b.ids[1], &b.work, &lower).unwrap(), Vec::<PathBuf>::new());

    assert_eq!(b.read(&source), "[[Работа:Отчёт]]");
}

#[test]
fn backlinks_include_notes_of_other_bases_named_by_their_base() {
    let b = bases();
    let report = b.write(&b.work.join("Отчёт.md"), "");
    b.write(&b.home.join("Заметка.md"), "текст [[Работа:Отчёт]]\n[[Нет:Отчёт]] [[Отчёт]]");
    b.write(&b.work.join("Своя.md"), "[[Работа:Отчёт]]");

    let mut found = b.core.backlinks(&b.work.to_string_lossy(), &report.to_string_lossy()).unwrap();
    found.sort_by(|left, right| left.title.cmp(&right.title));

    let found = found.iter().map(|link| (link.title.as_str(), link.offset)).collect::<Vec<_>>();
    assert_eq!(found, [("Личная:Заметка", 6), ("Своя", 0)]);
}
