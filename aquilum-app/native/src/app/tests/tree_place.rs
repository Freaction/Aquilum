use std::path::PathBuf;

use super::bookmarks::{choose, names, press_mode, start};
use super::tree_filter::bounds;
use super::*;
use crate::app::file_menu::FileCommand::Pin;
use crate::ui::file_tree::{Decor, ON};

#[test]
fn returning_to_the_files_restores_the_scroll_and_a_restyle_keeps_the_list() {
    let (mut h, vault) = start();
    for index in 0..80 {
        std::fs::write(vault.join(format!("н{index:02}.md")), "").unwrap();
    }
    h.app.tree.reload(&mut h.root);
    h.settle();
    choose(&mut h, &vault.join("н70.md"), Pin(true));
    let at = bounds(&h, h.app.tree.scroll_id().unwrap()).center();
    h.scroll((at.x, at.y), 1.0, (0.0, -900.0));
    h.deliver();
    let offset = h.app.tree.offset();
    assert!(offset > 300.0, "дерево не прокрутилось: {offset}");
    press_mode(&mut h, 1);
    assert_eq!((names(&h), h.app.tree.offset()), (vec!["н70".into()], 0.0));
    h.app.replace_root(&mut h.root);
    h.settle();
    assert_eq!(names(&h), ["н70"], "после перестройки окна вернулись файлы");
    press_mode(&mut h, 0);
    assert_eq!(h.app.tree.offset(), offset, "место в дереве потеряно");
}

fn long_lists() -> (Harness, PathBuf) {
    let (mut h, vault) = start();
    let notes: Vec<PathBuf> = (0..200).map(|index| vault.join(format!("н{index:03}.md"))).collect();
    notes.iter().for_each(|note| std::fs::write(note, "").unwrap());
    h.app.tree.reload(&mut h.root);
    h.app.tree.decorate(&mut h.root, Decor::Bookmark, &notes[..100], Some(ON));
    h.open(vault.join("Заметка.md"));
    h.settle();
    (h, vault)
}

fn scroll_tree(h: &mut Harness, by: f64) -> f64 {
    let at = bounds(h, h.app.tree.scroll_id().unwrap()).center();
    h.scroll((at.x, at.y), 1.0, (0.0, -by));
    h.deliver();
    h.app.tree.offset()
}

#[test]
fn a_restart_returns_to_the_same_list_and_place() {
    for shown in [0, 1] {
        let (mut h, _vault) = long_lists();
        press_mode(&mut h, 1);
        let favorites = scroll_tree(&mut h, 900.0);
        press_mode(&mut h, 0);
        let files = scroll_tree(&mut h, 2500.0);
        assert!(favorites > 500.0 && files > favorites, "{favorites} {files}");
        press_mode(&mut h, shown);
        h.app.persist();
        let mut h = h.restarted(1.0);
        h.app.show_active(&mut h.root);
        h.settle();
        let place = |h: &Harness| (names(h).len(), h.app.tree.offset());
        let (lists, places) = ([203, 100], [files, favorites]);
        assert_eq!(place(&h), (lists[shown], places[shown]), "после запуска открыт не тот список или не то место");
        let scroll = h.app.tree.scroll_id().unwrap();
        let real = h.root.get_widget(scroll).unwrap().downcast::<crate::ui::scroll::ScrollArea<masonry::widgets::Flex>>().unwrap().inner().offset();
        assert_eq!(real, places[shown], "список на экране стоит в другом месте");
        press_mode(&mut h, 1 - shown);
        assert_eq!(place(&h), (lists[1 - shown], places[1 - shown]), "место второго списка потеряно");
    }
}

#[test]
fn another_vault_and_back_returns_to_the_favorites_and_their_place() {
    let (mut h, vault) = long_lists();
    press_mode(&mut h, 1);
    let favorites = scroll_tree(&mut h, 900.0);
    let other = crate::test_dir::tempdir();
    std::fs::write(other.path().join("b.md"), "").unwrap();
    h.app.load_vault(&mut h.root, Some(other.path().to_path_buf()));
    h.settle();
    assert_eq!((names(&h), h.app.tree.offset()), (vec!["b".into()], 0.0));
    h.app.load_vault(&mut h.root, Some(vault));
    h.settle();
    assert_eq!((names(&h).len(), h.app.tree.offset()), (100, favorites));
}

#[test]
fn clearing_the_search_returns_to_the_place_before_it() {
    let (mut h, _vault) = long_lists();
    let files = scroll_tree(&mut h, 2500.0);
    h.app.tree.filter(&mut h.root, "н1");
    h.settle();
    assert_eq!(h.app.tree.offset(), 0.0);
    h.app.tree.filter(&mut h.root, "");
    h.settle();
    assert_eq!(h.app.tree.offset(), files);
}
