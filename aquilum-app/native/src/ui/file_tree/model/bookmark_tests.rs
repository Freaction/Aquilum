use super::tests::{names, tree};
use super::*;

fn pinned(paths: &[&str]) -> (tempfile::TempDir, TreeModel) {
    let (dir, mut model) = tree();
    let paths: Vec<PathBuf> = paths.iter().map(|path| dir.path().join(path)).collect();
    model.decorate(Decor::Bookmark, &paths, Some(ON));
    model.show_bookmarks(true);
    (dir, model)
}

fn shown(model: &TreeModel) -> Vec<String> {
    names(model).into_iter().map(|(name, depth)| format!("{}{name}", "  ".repeat(depth))).collect()
}

#[test]
fn notes_folders_and_pictures_are_listed_flat_with_folders_first() {
    let (_dir, model) = pinned(&["README.md", "Проекты/Вложенная", "картинка.png", "Проекты/Aquilum.md"]);
    assert_eq!(shown(&model), ["Вложенная", "Aquilum", "README", "картинка.png"]);
    assert!(model.rows()[0].folder && !model.rows()[1].folder);
}

#[test]
fn a_deep_folder_opens_in_place_and_stays_open_in_the_tree() {
    let (_dir, mut model) = pinned(&["Проекты/Вложенная"]);
    model.press(0, Modifiers::default());
    assert_eq!(shown(&model), ["Вложенная", "  глубоко"]);
    model.show_bookmarks(false);
    assert_eq!(shown(&model), ["Архив", "Проекты", "README", "картинка.png"]);
    model.press(1, Modifiers::default());
    assert_eq!(shown(&model)[1..4], ["Проекты", "  Вложенная", "    глубоко"]);
}

#[test]
fn a_folder_left_open_shows_its_notes_as_soon_as_the_list_appears() {
    let (dir, _) = tree();
    let deep = dir.path().join("Проекты/Вложенная");
    let mut model = TreeModel::new(Some(dir.path().to_path_buf()), [deep.clone()]);
    model.load_decor(Decor::Bookmark, [(deep, ON.to_owned())]);
    model.show_bookmarks(true);
    assert_eq!(shown(&model), ["Вложенная", "  глубоко"]);
}

#[test]
fn unpinning_removes_the_row_and_leaves_the_color() {
    let (dir, mut model) = pinned(&["README.md", "Архив"]);
    let readme = dir.path().join("README.md");
    model.decorate(Decor::Color, std::slice::from_ref(&readme), Some("blue"));
    assert_eq!(model.rows()[1].color, Some("blue"));
    model.decorate(Decor::Bookmark, std::slice::from_ref(&readme), None);
    assert_eq!(shown(&model), ["Архив"]);
    assert_eq!((model.decor(Decor::Color, &readme), model.decor(Decor::Bookmark, &readme)), (Some("blue"), None));
}

#[test]
fn a_deleted_note_leaves_the_list_and_returns_with_the_file() {
    let (dir, mut model) = pinned(&["README.md", "Архив"]);
    let readme = dir.path().join("README.md");
    std::fs::remove_file(&readme).unwrap();
    model.refresh_paths(std::slice::from_ref(&readme));
    assert_eq!(shown(&model), ["Архив"]);
    std::fs::write(&readme, "").unwrap();
    model.refresh_paths(std::slice::from_ref(&readme));
    assert_eq!(shown(&model), ["Архив", "README"]);
}

#[test]
fn a_renamed_parent_carries_its_pinned_children() {
    let (dir, mut model) = pinned(&["Проекты/Вложенная", "Проекты/Aquilum.md"]);
    model.press(0, Modifiers::default());
    let (from, to) = (dir.path().join("Проекты"), dir.path().join("Работа"));
    model.follow(&[(from.to_path_buf(), to.to_path_buf())]);
    assert_eq!(shown(&model), ["Вложенная", "  глубоко", "Aquilum"], "список моргнул до переименования на диске");
    assert_eq!(model.rows()[1].path, to.join("Вложенная/глубоко.md"));
    std::fs::rename(&from, &to).unwrap();
    model.refresh_paths(&[from, to.clone()]);
    assert_eq!(shown(&model), ["Вложенная", "  глубоко", "Aquilum"]);
    assert_eq!(model.rows()[2].path, to.join("Aquilum.md"));
}

#[test]
fn a_renamed_note_shows_its_new_name_and_only_changes_case_in_place() {
    let (dir, mut model) = pinned(&["README.md"]);
    model.follow(&[(dir.path().join("README.md").to_path_buf(), dir.path().join("Прочти.md").to_path_buf())]);
    assert_eq!(shown(&model), ["Прочти"]);
    model.follow(&[(dir.path().join("Прочти.md").to_path_buf(), dir.path().join("ПРОЧТИ.md").to_path_buf())]);
    assert_eq!(shown(&model), ["ПРОЧТИ"]);
    assert_eq!(model.decor_entries(Decor::Bookmark), [(dir.path().join("ПРОЧТИ.md"), ON)]);
}

#[test]
fn a_neighbour_with_the_same_beginning_is_not_moved() {
    let (dir, mut model) = tree();
    let twin = dir.path().join("Проекты 2");
    std::fs::create_dir(&twin).unwrap();
    model.decorate(Decor::Bookmark, std::slice::from_ref(&twin), Some(ON));
    model.follow(&[(dir.path().join("Проекты").to_path_buf(), dir.path().join("Работа").to_path_buf())]);
    assert!(model.decor(Decor::Bookmark, &twin).is_some());
}

#[test]
fn a_note_inside_a_pinned_folder_and_on_its_own_is_selected_once() {
    let (dir, mut model) = pinned(&["Проекты", "Проекты/Aquilum.md"]);
    model.press(0, Modifiers::default());
    assert_eq!(shown(&model), ["Проекты", "  Вложенная", "  Aquilum", "Aquilum"]);
    model.focus(3);
    assert_eq!(model.selection(), [dir.path().join("Проекты/Aquilum.md")], "одна заметка попала бы в действие дважды");
}

#[test]
fn the_search_looks_only_inside_the_pinned_items() {
    let (dir, mut model) = pinned(&["Проекты", "README.md"]);
    model.set_filter("глуб");
    model.set_index(index(dir.path()));
    assert_eq!(shown(&model), ["Проекты", "  Вложенная", "    глубоко"]);
    model.set_filter("стар");
    assert!(shown(&model).is_empty(), "нашлась заметка из незакреплённой папки");
    model.show_bookmarks(false);
    assert_eq!(shown(&model), ["Архив", "  Старое", "    старое"], "в дереве поиск должен работать по всей базе");
    model.show_bookmarks(true);
    model.set_filter("");
    assert_eq!(shown(&model), ["Проекты", "README"]);
}

#[test]
fn sorting_applies_to_the_pinned_list_too() {
    let (dir, mut model) = pinned(&["README.md", "Проекты/Aquilum.md", "Архив/Старое/старое.md"]);
    for (name, seconds) in [("README.md", 1_000), ("Проекты/Aquilum.md", 3_000), ("Архив/Старое/старое.md", 2_000)] {
        super::tests::touch(&dir.path().join(name), seconds);
    }
    model.set_sort(Sort::ModifiedNew);
    assert_eq!(shown(&model), ["Aquilum", "старое", "README"]);
    model.set_sort(Sort::NameDesc);
    assert_eq!(shown(&model), ["старое", "README", "Aquilum"]);
}

#[test]
fn an_empty_list_a_missing_vault_and_an_unknown_mark_show_nothing() {
    let (_dir, model) = pinned(&[]);
    assert!(model.rows().is_empty());
    let mut empty = TreeModel::new(None, []);
    empty.show_bookmarks(true);
    assert!(empty.rows().is_empty());
    let (dir, mut model) = tree();
    model.load_decor(Decor::Bookmark, [(dir.path().join("README.md"), "звезда".to_owned())]);
    model.show_bookmarks(true);
    assert!(model.rows().is_empty());
}

#[test]
fn collapsing_everything_closes_pinned_folders_and_brings_them_back() {
    let (_dir, mut model) = pinned(&["Проекты", "Архив"]);
    model.press(1, Modifiers::default());
    model.toggle_all();
    assert_eq!(shown(&model), ["Архив", "Проекты"]);
    model.toggle_all();
    assert_eq!(shown(&model), ["Архив", "Проекты", "  Вложенная", "  Aquilum"]);
}

#[test]
fn a_rename_touches_only_its_own_lists_in_a_big_open_tree() {
    let (dir, mut model) = tree();
    for number in 0..400 {
        let folder = dir.path().join(format!("папка {number}"));
        let notes = (0..50).map(|at| aquilum_core::files::models::FileItem::new(&folder.join(format!("{at}.md")), aquilum_core::files::models::FileItemType::File)).collect();
        model.directories.insert(identity(&folder), notes);
    }
    let started = std::time::Instant::now();
    model.follow(&[(dir.path().join("папка 7").to_path_buf(), dir.path().join("семь").to_path_buf())]);
    let spent = started.elapsed();
    let items = &model.directories[&identity(&dir.path().join("семь"))];
    assert_eq!((items.len(), items[0].id.as_str()), (50, dir.path().join("семь").join("0.md").to_str().unwrap()));
    assert!(!model.directories.contains_key(&identity(&dir.path().join("папка 7"))));
    println!("перенос в дереве на 20 тысяч строк занял {spent:?}");
    assert!(spent < std::time::Duration::from_millis(100), "перенос занял {spent:?}");
}
