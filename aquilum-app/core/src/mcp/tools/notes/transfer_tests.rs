use crate::app_core::{Core, CoreEvent};
use crate::mcp::tools::call;
use crate::search::paths::canonical_path;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Vaults {
    core: Arc<Core>,
    from: PathBuf,
    to: PathBuf,
    _directory: tempfile::TempDir,
}

impl Drop for Vaults {
    fn drop(&mut self) {
        self.core.shutdown();
    }
}

fn vaults() -> Vaults {
    let directory = tempfile::tempdir().unwrap();
    let root = canonical_path(directory.path());
    let (from, to, data) = (root.join("Личная"), root.join("Работа"), root.join("data"));
    for dir in [&from, &to, &data] {
        fs::create_dir_all(dir).unwrap();
    }
    let core = Core::open(&data, Arc::new(|_: CoreEvent| {}));
    for vault in [&from, &to] {
        core.ui_state.resolve_workspace(&vault.to_string_lossy(), 0).unwrap();
    }
    let mut config = core.settings.get_config();
    config.mcp.allow_write = true;
    core.settings.update_config(config).unwrap();
    write(&from, "Созвон.md", "Итоги\n\n![[кадр.png]]\n\n![схема](Files/схема.png)\n\n[[Ретро]] и [[Общая]]\n");
    write(&from, "Ретро.md", "[[Созвон]]\n");
    write(&from, "Общая.md", "[[Созвон]]\n\n![[схема.png]]\n");
    write(&from, "Files/кадр.png", "png");
    write(&from, "Files/схема.png", "png");
    for vault in [&from, &to] {
        let workspace = vault.to_string_lossy();
        core.search.open_guest(&workspace).unwrap();
        let indexed = (0..600).any(|_| {
            let done = !core.search.status(Some(&workspace)).updating;
            if !done {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            done
        });
        assert!(indexed, "база {workspace} не проиндексировалась за минуту");
    }
    Vaults { core, from, to, _directory: directory }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn move_notes(vaults: &Vaults, notes: &[&str]) -> Result<Value, String> {
    let arguments = json!({ "notes": notes, "workspace": vaults.from.to_string_lossy(), "toWorkspace": vaults.to.to_string_lossy() });
    call(&vaults.core, "move_note", &arguments)
}

fn rename(vaults: &Vaults, note: &str, title: &str) -> Value {
    call(&vaults.core, "rename_note", &json!({ "workspace": vaults.from.to_string_lossy(), "note": note, "title": title })).unwrap()
}

#[test]
fn each_rename_finds_the_links_the_rename_just_before_it_moved() {
    let vaults = vaults();
    let (mut retro, mut call_note) = ("Ретро".to_owned(), "Созвон".to_owned());
    for round in 1..=5 {
        rename(&vaults, &retro, &format!("Ретро {round}"));
        retro = format!("Ретро {round}");
        let renamed = rename(&vaults, &call_note, &format!("Созвон {round}"));
        call_note = format!("Созвон {round}");

        assert_eq!(renamed["updatedLinks"], 2, "круг {round}: {renamed}");
        assert_eq!(fs::read_to_string(vaults.from.join(format!("{retro}.md"))).unwrap(), format!("[[{call_note}]]\n"));
        assert!(fs::read_to_string(vaults.from.join(format!("{call_note}.md"))).unwrap().contains(&format!("[[{retro}]]")), "круг {round}");
    }
}

#[test]
fn a_move_right_after_a_rename_names_the_notes_by_their_new_paths() {
    let vaults = vaults();
    rename(&vaults, "Ретро", "Ретро 2");

    let moved = move_notes(&vaults, &["Созвон"]).unwrap();

    assert_eq!(moved["updatedLinks"], json!(["Общая.md", "Ретро 2.md", "Работа:Созвон.md"]));
    assert_eq!(fs::read_to_string(vaults.from.join("Ретро 2.md")).unwrap(), "[[Работа:Созвон]]
");
    assert!(fs::read_to_string(vaults.to.join("Созвон.md")).unwrap().ends_with("[[Личная:Ретро 2]] и [[Личная:Общая]]
"));
}

#[test]
fn a_batch_moves_its_own_files_copies_shared_ones_and_rewrites_links_across_the_border() {
    let vaults = vaults();
    write(&vaults.to, "План.md", "[[Личная:Созвон#Итоги|созвон]] и [[Личная:Общая]]
");

    let moved = move_notes(&vaults, &["Созвон", "Ретро"]).unwrap();

    assert_eq!(moved["moved"], json!(["Созвон.md", "Ретро.md"]));
    assert_eq!(moved["updatedLinks"], json!(["Общая.md", "Работа:Созвон.md", "Работа:План.md"]));
    let read = |path: &Path| fs::read_to_string(path).unwrap();
    assert_eq!(read(&vaults.from.join("Общая.md")), "[[Работа:Созвон]]

![[схема.png]]
");
    assert!(read(&vaults.to.join("Созвон.md")).ends_with("[[Ретро]] и [[Личная:Общая]]
"), "ссылка внутри пачки осталась простой");
    assert_eq!(read(&vaults.to.join("Ретро.md")), "[[Созвон]]
");
    assert_eq!(read(&vaults.to.join("План.md")), "[[Созвон#Итоги|созвон]] и [[Личная:Общая]]
", "в своей базе имя базы не нужно");
    assert_eq!(moved["files"], json!({ "moved": ["Files/кадр.png"], "copied": ["Files/схема.png"] }));
    for path in ["Созвон.md", "Ретро.md", "Files/кадр.png", "Files/схема.png"] {
        assert!(vaults.to.join(path).is_file(), "{path} не в новой базе");
    }
    assert!(!vaults.from.join("Созвон.md").exists() && !vaults.from.join("Files/кадр.png").exists());
    assert!(vaults.from.join("Files/схема.png").is_file(), "общая картинка осталась у второй заметки");
}

#[test]
fn a_book_note_takes_its_book_along_and_the_place_in_it_is_found_in_the_new_vault() {
    let vaults = vaults();
    write(&vaults.from, "Files/Война и мир.epub", "книга");
    write(&vaults.from, "Война и мир.md", "---\nПуть к файлу: Files/Война и мир.epub\ncover: https://example.com/a.jpg\nrelated: Ретро.md\n---\n");
    let key = crate::progress::key(&vaults.from.join("Files/Война и мир.epub")).unwrap();
    vaults.core.remember_position(&vaults.from, &key, 0.4, Some("epubcfi(/6/8)".into()), false).unwrap();

    let moved = move_notes(&vaults, &["Война и мир"]).unwrap();

    assert_eq!(moved["files"], json!({ "moved": ["Files/Война и мир.epub"], "copied": [] }), "заметка из поля не переносится как файл");
    let book = vaults.to.join("Files/Война и мир.epub");
    assert!(book.is_file() && !vaults.from.join("Files/Война и мир.epub").exists());
    assert!(vaults.from.join("Ретро.md").is_file());
    let key = crate::progress::key(&book).unwrap();
    assert_eq!(vaults.core.last_position(&vaults.to, &key), Some((0.4, Some("epubcfi(/6/8)".into()))));
    let own = vaults.to.join(".aquilum").join("progress").join(format!("{}.json", vaults.core.history.device()));
    assert!(fs::read_to_string(own).unwrap().contains(&key), "место уехало бы на другие устройства только после первого чтения в новой базе");
}

#[test]
fn a_different_file_under_the_same_path_in_the_target_stops_the_move_and_the_same_one_is_reused() {
    let vaults = vaults();
    write(&vaults.from, "Files/Война и мир.epub", "книга");
    write(&vaults.from, "Война и мир.md", "---\nПуть к файлу: Files/Война и мир.epub\n---\n");
    write(&vaults.to, "Files/Война и мир.epub", "другое издание");

    let error = move_notes(&vaults, &["Война и мир"]).unwrap_err();

    assert!(error.contains("Files/Война и мир.epub"), "{error}");
    assert!(vaults.from.join("Война и мир.md").is_file(), "заметка указала бы на чужую книгу");
    write(&vaults.to, "Files/Война и мир.epub", "книга");
    let moved = move_notes(&vaults, &["Война и мир"]).unwrap();
    assert_eq!(moved["files"], json!({ "moved": [], "copied": [] }));
    assert!(vaults.to.join("Война и мир.md").is_file());
}

#[test]
fn a_name_taken_in_the_target_stops_the_whole_batch_before_anything_moves() {
    let vaults = vaults();
    write(&vaults.to, "Ретро.md", "уже есть");

    let error = move_notes(&vaults, &["Созвон", "Ретро"]).unwrap_err();

    assert!(error.contains("Ретро.md"), "{error}");
    assert!(vaults.from.join("Созвон.md").is_file() && !vaults.to.join("Созвон.md").exists());
}

#[test]
fn backlinks_name_a_note_of_the_other_base_by_that_base() {
    let vaults = vaults();
    write(&vaults.to, "Папка/План.md", "[[Личная:Созвон]]");

    let found = call(&vaults.core, "backlinks", &json!({ "workspace": vaults.from.to_string_lossy(), "note": "Созвон" })).unwrap();

    let mut paths = found["backlinks"].as_array().unwrap().iter().map(|link| link["path"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    paths.sort();
    assert_eq!(paths, ["Общая.md", "Работа:Папка/План.md", "Ретро.md"]);
}
