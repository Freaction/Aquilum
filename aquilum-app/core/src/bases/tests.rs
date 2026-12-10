use super::{elsewhere, Elsewhere};
use crate::app_core::{Core, CoreEvent};
use crate::search::paths::canonical_path;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn folder(root: &Path, path: &str) -> PathBuf {
    let folder = root.join(path);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn write(root: &Path, path: &str) -> PathBuf {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "").unwrap();
    path
}

#[test]
fn a_base_is_named_by_its_folder_and_twins_or_strangers_are_told_apart() {
    let directory = tempfile::tempdir().unwrap();
    let root = canonical_path(directory.path());
    let (copy, old, deep) = (folder(&root, "Копия/NeuroNet"), folder(&root, "OneDrive/NeuroNet"), folder(&root, "Глубокие перемены"));
    let known = vec![copy, old.clone(), deep.clone()];

    assert_eq!(elsewhere(&known, "Глубокие перемены:Выгрузки/Выгрузка 10.12.2026"), Some(Elsewhere::Base(deep.clone(), "Выгрузки/Выгрузка 10.12.2026")));
    assert_eq!(elsewhere(&known, "глубокие ПЕРЕМЕНЫ:Курс#Раздел|подпись"), Some(Elsewhere::Base(deep.clone(), "Курс#Раздел|подпись")));
    assert_eq!(elsewhere(&known, "Глубокие перемены:"), Some(Elsewhere::Base(deep, "")));
    assert_eq!(elsewhere(&known, "NeuroNet:Выгрузки"), Some(Elsewhere::Twins("NeuroNet")));
    assert_eq!(elsewhere(&known, "OneDrive/NeuroNet:Выгрузки"), Some(Elsewhere::Base(old.clone(), "Выгрузки")));
    assert_eq!(elsewhere(&known, " нет такой :Заметка"), Some(Elsewhere::Unknown("нет такой")));
    assert_eq!(elsewhere(&known, "Neuro:Заметка"), Some(Elsewhere::Unknown("Neuro")), "имя базы сравнивается целиком");
    assert_eq!(elsewhere(&[], "NeuroNet:Заметка"), Some(Elsewhere::Unknown("NeuroNet")));
    for plain in ["Заметка", ":Заметка", "Заметка#Раздел: подробности", "Заметка|подпись: текст"] {
        assert_eq!(elsewhere(&known, plain), None, "{plain}");
    }
}

struct Bases {
    core: Arc<Core>,
    root: PathBuf,
    here: PathBuf,
    there: PathBuf,
    _directory: tempfile::TempDir,
}

impl Drop for Bases {
    fn drop(&mut self) {
        self.core.shutdown();
    }
}

impl Bases {
    fn open(&self, base: &Path) {
        self.core.ui_state.resolve_workspace(&base.to_string_lossy(), 0).unwrap();
    }

    fn resolve(&self, targets: &[&str]) -> Vec<Option<PathBuf>> {
        let targets = targets.iter().map(|target| (*target).to_owned()).collect::<Vec<_>>();
        let source = self.here.join("Папка/Источник.md");
        let found = self.core.resolve_wiki_links(&self.here.to_string_lossy(), &source.to_string_lossy(), &targets).unwrap();
        found.paths.into_iter().map(|path| path.map(|path| canonical_path(Path::new(&path)))).collect()
    }
}

fn bases() -> Bases {
    let directory = tempfile::tempdir().unwrap();
    let root = canonical_path(directory.path());
    let (here, there) = (folder(&root, "Личная"), folder(&root, "Работа"));
    for path in ["Созвон.md", "Папка/Источник.md"] {
        write(&here, path);
    }
    for path in ["Отчёт.md", "Проекты/План.md", "Проекты/Итоги.md", "Архив/Итоги.md"] {
        write(&there, path);
    }
    let core = Core::open(&folder(&root, "data"), Arc::new(|_: CoreEvent| {}));
    let bases = Bases { core, root, here, there, _directory: directory };
    for base in [&bases.here, &bases.there] {
        bases.open(base);
    }
    let workspace = bases.here.to_string_lossy();
    bases.core.search.prepare(&workspace).unwrap();
    let indexed = (0..600).any(|_| {
        let done = !bases.core.search.status(Some(&workspace)).updating;
        if !done {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        done
    });
    assert!(indexed, "база {workspace} не проиндексировалась за минуту");
    bases
}

#[test]
fn a_link_into_another_base_resolves_there_and_a_plain_link_stays_at_home() {
    let bases = bases();
    let (here, there) = (&bases.here, &bases.there);

    let found = bases.resolve(&[
        "Работа:Отчёт",
        "работа : отчёт.md#Раздел|подпись",
        "Работа:Проекты/План",
        "Работа:План",
        "Работа:Нет такой",
        "Работа:",
        "Работа:#Раздел",
        "Личная:Созвон",
        "Созвон",
        "Нет такой",
        "Нет базы:Отчёт",
        ":Созвон",
    ]);

    let note = |root: &Path, path: &str| Some(canonical_path(&root.join(path)));
    assert_eq!(
        found,
        [
            note(there, "Отчёт.md"),
            note(there, "Отчёт.md"),
            note(there, "Проекты/План.md"),
            note(there, "Проекты/План.md"),
            None,
            None,
            None,
            note(here, "Созвон.md"),
            note(here, "Созвон.md"),
            None,
            None,
            None,
        ]
    );
    assert_eq!(bases.core.resolve_wiki_link(here, &here.join("Созвон.md"), "Работа:Отчёт"), Some(there.join("Отчёт.md")));
    assert_eq!(bases.core.resolve_wiki_link(here, &here.join("Созвон.md"), "Созвон"), Some(canonical_path(&here.join("Созвон.md"))));
    assert_eq!(bases.core.resolve_wiki_link(here, &here.join("Созвон.md"), "Нет базы:Созвон"), None);
}

#[test]
fn suggestions_for_another_base_come_from_it_with_the_name_as_typed_and_the_current_index_stays() {
    let bases = bases();
    let here = bases.here.to_string_lossy().into_owned();
    let suggest = |query: &str| bases.core.suggest_notes(&here, query, 10).unwrap();
    assert_eq!(suggest("Созв"), ["Созвон"]);

    let ready = (0..600).find_map(|_| {
        let found = suggest("работа : От");
        if found.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        (!found.is_empty()).then_some(found)
    });
    assert_eq!(ready.expect("подсказки из другой базы не пришли за минуту"), ["работа : Отчёт"]);
    assert_eq!(suggest("Работа:Пла"), ["Работа:План"]);
    assert_eq!(suggest("Личная:Созв"), ["Личная:Созвон"]);
    assert!(suggest("Нет базы:Отч").is_empty());
    assert!(suggest("Работа:").is_empty());
    assert_eq!(bases.core.search.active_root(), Some(bases.here.clone()), "подсказка подменила открытую базу");
    assert_eq!(suggest("Созв"), ["Созвон"]);
}

#[test]
fn a_title_shared_by_two_notes_of_the_other_base_resolves_to_one_of_them() {
    let bases = bases();

    let found = bases.resolve(&["Работа:Итоги"]);

    let candidates = [canonical_path(&bases.there.join("Проекты/Итоги.md")), canonical_path(&bases.there.join("Архив/Итоги.md"))];
    assert!(found[0].as_ref().is_some_and(|path| candidates.contains(path)), "{found:?}");
}

#[test]
fn naming_the_current_base_picks_the_note_nearest_to_the_source_like_a_plain_link() {
    let bases = bases();
    let other = write(&bases.here, "Другая/Источник.md");
    bases.core.search.queue(&[other], false);
    bases.core.search.catch_up();

    let found = bases.resolve(&["Личная:Источник", "Источник"]);

    let nearest = Some(canonical_path(&bases.here.join("Папка/Источник.md")));
    assert_eq!(found, [nearest.clone(), nearest]);
}

#[test]
fn a_second_base_with_the_same_name_makes_the_link_ambiguous_and_unresolved() {
    let bases = bases();
    let twin = folder(&bases.root, "Архив/Работа");
    write(&twin, "Отчёт.md");
    bases.open(&twin);

    assert_eq!(bases.resolve(&["Работа:Отчёт"]), [None]);
    assert_eq!(bases.core.elsewhere("работа:Отчёт"), Some(Elsewhere::Twins("работа")));
    assert_eq!(bases.core.elsewhere("Архив/Работа:Отчёт"), Some(Elsewhere::Base(twin.clone(), "Отчёт")));
    assert_eq!(bases.resolve(&["Архив/Работа:Отчёт"]), [Some(canonical_path(&twin.join("Отчёт.md")))]);

    bases.core.ui_state.forget_workspace(bases.core.ui_state.workspace(&twin).unwrap().id).unwrap();
    assert_eq!(bases.resolve(&["Работа:Отчёт"]), [Some(canonical_path(&bases.there.join("Отчёт.md")))], "убранная из списка база не мешает");
}
