use std::path::PathBuf;

use super::tree_follow::{color, file, rename, run, start};
use crate::ui::file_tree::Decor;
use crate::app::file_menu::FileCommand;

#[test]
fn the_home_page_follows_a_renamed_note_and_its_folder() {
    let (mut h, vault) = start();
    let home = file(&mut h, "Проекты/Главная.md", None);
    h.app.workspace.core.search.prepare(&vault.to_string_lossy()).unwrap();
    h.app.workspace.core.ui_state.set_home_page(&vault.to_string_lossy(), "Главная").unwrap();
    h.app.refresh_home();
    assert!(h.wait_for(|h| h.app.home.as_deref() == Some(home.as_path())), "домашняя страница не нашлась: {:?}", h.app.home);
    let renamed = vault.join("Проекты").join("Начало.md");
    rename(&mut h, &home, &renamed);
    h.app.refresh_home();
    assert!(h.wait_for(|h| h.app.home.as_deref() == Some(renamed.as_path())), "после переименования заметки: {:?}", h.app.home);
    rename(&mut h, &vault.join("Проекты"), &vault.join("Работа"));
    h.app.refresh_home();
    let moved = vault.join("Работа").join("Начало.md");
    assert!(h.wait_for(|h| h.app.home.as_deref() == Some(moved.as_path())), "после переименования папки: {:?}", h.app.home);
}

#[cfg(windows)]
#[test]
fn a_crowd_of_moved_notes_redraws_the_tree_once() {
    let (mut h, vault) = start();
    let folder = vault.join("Проекты");
    std::fs::create_dir(&folder).unwrap();
    for number in 0..100 {
        std::fs::write(folder.join(format!("{number}.md")), "").unwrap();
    }
    h.app.tree.reload(&mut h.root);
    h.app.tree.reveal(&mut h.root, &folder.join("7.md"));
    let noted = folder.join("7.md");
    h.app.tree.decorate(&mut h.root, Decor::Color, std::slice::from_ref(&noted), Some("blue"));
    h.step();
    run(&mut h, vec![folder.clone()], FileCommand::Dissolve);
    let events = h.app.workspace.drain_events();
    let moves: Vec<_> = events.into_iter().filter_map(|event| if let aquilum_core::CoreEvent::Relocated { from, to } = event { Some((from, to)) } else { None }).collect();
    assert_eq!(moves.len(), 100);
    let mut spent = |moves: &[(PathBuf, PathBuf)]| {
        let started = std::time::Instant::now();
        h.app.follow_moves(&mut h.root, moves);
        started.elapsed()
    };
    let (one, rest) = (spent(&moves[..1]), spent(&moves[1..]));
    assert_eq!((color(&h, &vault.join("7.md")), folder.exists()), (Some("blue"), false));
    assert!(rest < one * 25, "одна заметка {one:?}, остальные 99 {rest:?}");
}
