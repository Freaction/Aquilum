use std::path::{Path, PathBuf};

use super::*;
use crate::i18n::t_with;
use crate::ui::editor::TextEditor;

fn follow(h: &mut Harness, raw: &str, new_tab: bool) -> bool {
    let opened = h.app.open_target(&mut h.root, crate::links::Target::Wiki(raw.into()), new_tab);
    h.deliver();
    opened
}

fn notes(h: &Harness) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(h.vault.path())
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".md"))
        .collect();
    names.sort();
    names
}

fn tabs(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|name| Some((*name).to_owned())).collect()
}

#[test]
fn heading_link_opens_the_note_at_the_heading_without_creating_files() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    std::fs::write(vault.join("a.md"), "[[Заметка#Раздел]]").unwrap();
    std::fs::write(vault.join("Заметка.md"), "# Первый\n\nтекст\n\n## Раздел\n\nещё").unwrap();
    h.open(vault.join("a.md"));
    assert!(follow(&mut h, "Заметка#Раздел|подпись", true));
    assert_eq!(h.tab_paths(), tabs(&["a", "Заметка"]));
    assert_eq!(caret(&h), "# Первый\n\nтекст\n\n".len());
    assert_eq!(notes(&h), ["a.md", "Заметка.md"]);
}

#[test]
fn link_to_a_missing_note_with_an_anchor_creates_a_clean_file_name() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    std::fs::write(vault.join("a.md"), "текст").unwrap();
    h.open(vault.join("a.md"));
    assert!(follow(&mut h, "Новая#Раздел|подпись", false));
    assert_eq!(notes(&h), ["a.md", "Новая.md"]);
    assert_eq!(h.tab_paths(), tabs(&["Новая"]));
}

#[test]
fn link_to_a_heading_of_the_current_note_stays_in_it() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    std::fs::write(vault.join("b.md"), "# А\n\n## Раздел\n\nтекст").unwrap();
    h.open(vault.join("b.md"));
    let before = notes(&h);
    assert!(follow(&mut h, "#Раздел", false));
    assert_eq!(notes(&h), before);
    assert_eq!(h.tab_paths(), tabs(&["b"]));
    assert_eq!(caret(&h), "# А\n\n".len());
    assert!(follow(&mut h, "#Нет такого", true));
    assert_eq!(notes(&h), before);
    assert_eq!(h.tab_paths(), tabs(&["b"]));
}

fn base(h: &Harness, places: &Path, name: &str, notes: &[(&str, &str)]) -> PathBuf {
    let root = places.join(name);
    std::fs::create_dir_all(&root).unwrap();
    for (note, text) in notes {
        let path = root.join(note);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    h.app.workspace.core.ui_state.resolve_workspace(&root.to_string_lossy(), 1).unwrap();
    root
}

fn home(h: &Harness) -> PathBuf {
    h.app.tree.root().unwrap().to_path_buf()
}

fn listed_warning(h: &Harness) -> Option<String> {
    match &h.app.popup {
        Some(Popup::Workspaces(state)) => state.error.clone(),
        _ => None,
    }
}

#[test]
fn a_link_into_another_base_switches_to_it_and_opens_the_note_at_the_heading() {
    let mut h = Harness::new();
    let places = crate::test_dir::tempdir();
    let work = base(&h, places.path(), "Работа", &[("Отчёт.md", "# Отчёт\n\nтекст\n\n## Итоги\n\nвсё")]);
    let home = home(&h);
    h.open(home.join("a.md"));

    assert!(follow(&mut h, "работа : Отчёт#Итоги|подпись", false));
    assert_eq!(h.app.tree.root(), Some(work.as_path()));
    assert_eq!(h.tab_paths(), tabs(&["Отчёт"]));
    assert_eq!(caret(&h), "# Отчёт\n\nтекст\n\n".len());

    let back = format!("{}:a", home.file_name().unwrap().to_string_lossy());
    assert!(follow(&mut h, &back, false));
    assert_eq!(h.app.tree.root(), Some(home.as_path()));
    assert_eq!(h.tab_paths(), tabs(&["a"]), "у базы свои вкладки, переход их не путает");
}

#[test]
fn a_missing_note_of_another_base_is_created_in_that_base_and_never_at_home() {
    let mut h = Harness::new();
    let places = crate::test_dir::tempdir();
    let work = base(&h, places.path(), "Работа", &[]);
    let home = home(&h);
    h.open(home.join("a.md"));
    let before = notes(&h);

    assert!(follow(&mut h, "Работа:Новая", false));
    assert!(crate::vault_files::notes_dir(&h.app.workspace.core, &work).join("Новая.md").is_file());
    assert_eq!(h.app.tree.root(), Some(work.as_path()));
    assert!(follow(&mut h, "Работа:Папка/Вторая", false));
    assert!(work.join("Папка").join("Вторая.md").is_file());
    assert_eq!(notes(&h), before);
}

#[test]
fn naming_only_the_base_switches_to_it_without_creating_a_note() {
    let mut h = Harness::new();
    let places = crate::test_dir::tempdir();
    let work = base(&h, places.path(), "Работа", &[]);
    let home = home(&h);
    h.open(home.join("a.md"));

    follow(&mut h, "Работа:", false);
    assert_eq!(h.app.tree.root(), Some(work.as_path()));
    follow(&mut h, &format!("{}:#Раздел", home.file_name().unwrap().to_string_lossy()), false);
    assert_eq!(h.app.tree.root(), Some(home.as_path()));
    assert!(std::fs::read_dir(&work).unwrap().flatten().all(|entry| !entry.file_name().to_string_lossy().ends_with(".md")), "в базе появилась заметка");
}

#[test]
fn a_base_missing_from_the_list_or_from_the_disk_opens_the_list_with_a_short_warning() {
    let mut h = Harness::new();
    let places = crate::test_dir::tempdir();
    let gone = base(&h, places.path(), "Пропала", &[]);
    std::fs::remove_dir_all(&gone).unwrap();
    let home = home(&h);
    h.open(home.join("a.md"));
    let before = notes(&h);

    for (raw, name) in [("Нигде:Заметка", "Нигде"), ("Пропала:Заметка", "Пропала"), ("Нигде:Заметка", "Нигде")] {
        assert!(!follow(&mut h, raw, false));
        assert_eq!(listed_warning(&h), Some(t_with("workspaces.linkUnknown", &[("name", name)])), "{raw}");
    }
    assert_eq!(notes(&h), before, "ссылка в неизвестную базу создала заметку");
    assert_eq!(h.app.tree.root(), Some(home.as_path()));
    assert_eq!(h.tab_paths(), tabs(&["a"]));
}

#[test]
fn two_bases_with_one_name_ask_for_the_folder_and_the_folder_picks_one() {
    let mut h = Harness::new();
    let places = crate::test_dir::tempdir();
    base(&h, &places.path().join("Дом"), "Работа", &[("Отчёт.md", "дом")]);
    let office = base(&h, &places.path().join("Офис"), "Работа", &[("Отчёт.md", "офис")]);
    h.open(home(&h).join("a.md"));

    assert!(!follow(&mut h, "Работа:Отчёт", false));
    assert_eq!(listed_warning(&h), Some(t_with("workspaces.linkTwins", &[("name", "Работа")])));
    h.escape();
    assert!(h.app.popup.is_none());
    assert!(follow(&mut h, "офис/работа:Отчёт", false));
    assert_eq!(h.app.tree.root(), Some(office.as_path()));
    assert_eq!(h.body_text(), "офис");
}

#[test]
fn opening_a_path_of_another_base_switches_to_it_and_a_loose_file_keeps_the_base() {
    let mut h = Harness::new();
    let places = crate::test_dir::tempdir();
    let work = base(&h, places.path(), "Работа", &[("Отчёт.md", "отчёт")]);
    let home = home(&h);
    let loose = places.path().join("Сам по себе.md");
    std::fs::write(&loose, "файл").unwrap();

    assert!(h.open(work.join("Отчёт.md")));
    assert_eq!(h.app.tree.root(), Some(work.as_path()));
    assert_eq!(h.body_text(), "отчёт");
    assert!(h.open(loose));
    assert_eq!(h.app.tree.root(), Some(work.as_path()), "файл вне баз не переключает базу");
    assert!(h.open(home.join("a.md")));
    assert_eq!(h.app.tree.root(), Some(home.as_path()));
}

#[test]
fn the_editor_marks_only_links_with_a_base_problem_and_follows_the_list_of_bases() {
    let mut h = Harness::new();
    let places = crate::test_dir::tempdir();
    base(&h, places.path(), "Работа", &[("Отчёт.md", "")]);
    let note = h.write_note("Ссылки.md", "Текст [[Работа:Отчёт]] и [[Нигде:Заметка]] и [[Работа:Нет такой]] и [[Нет такой]]");
    h.open(note);
    let editor = h.app.editor_id().unwrap();
    let warnings = |h: &Harness| h.root.get_widget(editor).and_then(|w| w.downcast::<TextEditor>()).unwrap().inner().warnings().into_iter().map(|(_, text)| text).collect::<Vec<_>>();
    let unknown = t_with("workspaces.linkUnknown", &[("name", "Нигде")]);
    assert!(wait_until(3000, 10, || {
        h.step();
        warnings(&h) == [unknown.clone()]
    }), "{:?}", warnings(&h));

    base(&h, places.path(), "Нигде", &[]);
    base(&h, &places.path().join("Архив"), "Работа", &[]);
    h.app.open_workspaces(&mut h.root);
    h.escape();
    let twins = t_with("workspaces.linkTwins", &[("name", "Работа")]);
    assert!(wait_until(3000, 10, || {
        h.step();
        warnings(&h) == [twins.clone(), twins.clone()]
    }), "после смены списка баз: {:?}", warnings(&h));
}
