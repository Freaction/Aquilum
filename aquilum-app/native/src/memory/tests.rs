use super::*;
use crate::ui::file_tree::ON;

fn vault() -> tempfile::TempDir {
    let vault = crate::test_dir::tempdir();
    std::fs::create_dir(vault.path().join("Папка")).unwrap();
    for name in ["a.md", "Папка/б.md"] {
        std::fs::write(vault.path().join(name), "").unwrap();
    }
    vault
}

fn mark(state: &mut State, decor: Decor, path: &str) {
    state.decor.entry(decor).or_default().insert(path.into(), ON.into());
}

#[test]
fn the_state_comes_back_from_the_folder_of_the_vault() {
    let vault = vault();
    let memory = Memory::open(Some(vault.path()));
    assert_eq!(*memory.state(), State::default());
    assert!(!vault.path().join(AQUILUM_FOLDER).exists(), "файл появился раньше первой перемены");
    memory.edit(|state| {
        state.expanded.push("Папка".into());
        state.offsets = [120.5, 34.0];
        state.bookmarks = true;
        mark(state, Decor::Bookmark, "Папка/б.md");
    });
    let kept = memory.state().clone();
    assert_eq!(*Memory::open(Some(vault.path())).state(), kept);
}

#[test]
fn many_changes_make_few_writes_and_no_change_makes_none() {
    let vault = vault();
    let memory = Memory::open(Some(vault.path()));
    let (hold, held) = std::sync::mpsc::channel::<()>();
    crate::disk::run(move || {
        let _ = held.recv();
    });
    for at in 0..500 {
        memory.edit(|state| state.offsets[0] = f64::from(at));
    }
    assert!(memory.0.queued.load(Ordering::Acquire));
    assert_eq!(Arc::strong_count(&memory.0), 2, "в очереди больше одной записи");
    drop(hold);
    crate::disk::wait();
    assert_eq!(Memory::open(Some(vault.path())).state().offsets[0], 499.0, "записано не последнее место");
    std::fs::remove_file(file(vault.path())).unwrap();
    memory.edit(|state| state.offsets[0] = 499.0);
    crate::disk::wait();
    assert!(!file(vault.path()).exists(), "файл переписан без перемен");
    assert_eq!(Arc::strong_count(&memory.0), 1, "запись держит память после работы");
}

#[test]
fn marks_of_deleted_files_leave_once_the_trash_is_empty() {
    let vault = vault();
    let memory = Memory::open(Some(vault.path()));
    memory.edit(|state| {
        state.expanded.push("Папка".into());
        for path in ["a.md", "Папка", "Папка/б.md"] {
            mark(state, Decor::Bookmark, path);
        }
    });
    let trash = trash_path(vault.path());
    std::fs::create_dir(&trash).unwrap();
    std::fs::rename(vault.path().join("Папка"), trash.join("Папка")).unwrap();
    let kept = |_: ()| Memory::open(Some(vault.path())).state().clone();
    assert_eq!((kept(()).decor[&Decor::Bookmark].len(), kept(()).expanded.len()), (3, 1), "отметки ушли, пока папка в корзине");
    std::fs::remove_dir_all(&trash).unwrap();
    let left = kept(());
    assert_eq!((left.decor[&Decor::Bookmark].keys().map(String::as_str).collect::<Vec<_>>(), left.expanded.len()), (vec!["a.md"], 0));
}

#[test]
fn a_renamed_folder_of_the_vault_takes_the_state_along() {
    let place = crate::test_dir::tempdir();
    let (old, new) = (place.path().join("Старая"), place.path().join("Новая"));
    std::fs::create_dir(&old).unwrap();
    let memory = Memory::open(Some(&old));
    memory.edit(|state| state.offsets[0] = 7.0);
    crate::disk::wait();
    std::fs::rename(&old, &new).unwrap();
    assert_eq!(Memory::open(Some(&new)).state().offsets[0], 7.0);
    memory.edit(|state| state.offsets[0] = 9.0);
    crate::disk::wait();
    assert!(!old.exists(), "запись в прежнее место создала папку заново");
}

#[test]
fn a_broken_file_and_an_absent_vault_start_empty() {
    let vault = vault();
    std::fs::create_dir(vault.path().join(AQUILUM_FOLDER)).unwrap();
    std::fs::write(file(vault.path()), "{не json").unwrap();
    assert_eq!(*Memory::open(Some(vault.path())).state(), State::default());
    let nowhere = Memory::open(None);
    nowhere.edit(|state| state.bookmarks = true);
    crate::disk::wait();
    assert_eq!((nowhere.root(), nowhere.relative(vault.path())), (None, None));
}

fn shared(data: &Path, vaults: &[&Path]) {
    let keys: Vec<String> = vaults.iter().map(|vault| aquilum_core::search::paths::identity(vault)).collect();
    let each = |value: &str| format!("{{{}}}", keys.iter().map(|key| format!("{key:?}:{value}")).collect::<Vec<_>>().join(","));
    let tree = format!(
        r#"{{"workspaces":{},"sorts":{},"colors":{},"icons":{},"offsets":{}}}"#,
        each(r#"["Папка"]"#), each(r#""modifiedNew""#), each(r#"{"a.md":"blue"}"#), each(r#"{"Папка":"star"}"#), each("120.5")
    );
    std::fs::write(data.join("expanded-folders.json"), tree).unwrap();
    std::fs::write(data.join("navigation.json"), each(r#"{"entries":["a.md","Папка/б.md"],"index":0}"#)).unwrap();
    let open: Vec<PathBuf> = vaults.iter().map(|vault| vault.join("a.md")).collect();
    std::fs::write(data.join("interface.json"), format!(r#"{{"scale":1.0,"metadataExpanded":{open:?}}}"#)).unwrap();
}

#[test]
fn the_shared_files_are_split_between_the_vaults_once() {
    let (data, first, second) = (crate::test_dir::tempdir(), vault(), vault());
    shared(data.path(), &[first.path(), second.path()]);
    split(data.path());
    for vault in [&first, &second] {
        let state = Memory::open(Some(vault.path())).state().clone();
        let names = |decor: Decor| state.decor[&decor].iter().map(|(path, name)| (path.as_str(), name.as_str())).collect::<Vec<_>>();
        assert_eq!((names(Decor::Color), names(Decor::Icon), names(Decor::Properties)), (vec![("a.md", "blue")], vec![("Папка", "star")], vec![("a.md", ON)]));
        assert_eq!((&state.expanded[..], state.sort, state.offsets, state.bookmarks), (&["Папка".to_owned()][..], Sort::ModifiedNew, [120.5, 0.0], false));
        assert_eq!((state.visited.len(), state.visit), (2, Some(0)));
    }
    let left: Vec<_> = std::fs::read_dir(data.path()).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(left, ["interface.json"], "общие файлы остались");
}

#[test]
fn an_absent_vault_keeps_the_shared_files_and_a_ready_one_is_not_overwritten() {
    let (data, ready, away) = (crate::test_dir::tempdir(), vault(), crate::test_dir::tempdir());
    let away = away.path().join("флешка");
    shared(data.path(), &[ready.path(), &away]);
    let memory = Memory::open(Some(ready.path()));
    memory.edit(|state| state.offsets[0] = 5.0);
    crate::disk::wait();
    split(data.path());
    assert_eq!(Memory::open(Some(ready.path())).state().offsets[0], 5.0, "свежая память затёрта старой");
    assert!(data.path().join("expanded-folders.json").exists(), "отметки недоступной базы потеряны");
    std::fs::create_dir(&away).unwrap();
    std::fs::write(away.join("a.md"), "").unwrap();
    split(data.path());
    assert_eq!(Memory::open(Some(&away)).state().decor[&Decor::Color]["a.md"], "blue");
    assert!(!data.path().join("expanded-folders.json").exists());
}
