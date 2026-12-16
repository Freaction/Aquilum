use super::*;
use super::tree_filter::{bounds, field, names, start};
use crate::interface::Side;
use crate::ui::keymap::{self, Command, Scope};
use crate::ui::tokens::size;

fn pixels(h: &mut Harness) -> Vec<u32> {
    h.frame(W as u16, H as u16, 1.0).frame_pixels().to_vec()
}

fn caps_shown(h: &mut Harness) -> bool {
    let field = bounds(h, field(h));
    let pixels = pixels(h);
    let y = field.center().y as usize;
    let fill = pixels[y * W as usize + field.center().x as usize];
    (field.x1 as usize - 40..field.x1 as usize).any(|x| pixels[y * W as usize + x] != fill)
}

#[test]
fn the_search_field_shows_no_shortcut_caps_with_or_without_focus() {
    let (_vault, mut h) = start();
    assert!(!caps_shown(&mut h), "в пустом поиске нарисованы клавиши");
    let center = bounds(&h, field(&h)).center();
    h.click(center.x, center.y);
    assert_eq!(h.root.focused_widget(), Some(field(&h)));
    assert!(!caps_shown(&mut h), "клавиши появились в поле с фокусом");
}

#[test]
fn ctrl_shift_e_opens_the_sidebar_and_focuses_the_search() {
    let (_vault, mut h) = start();
    let chord = keymap::command(&[Scope::Global], &Key::Character("e".into()), crate::test_dir::command() | Modifiers::SHIFT);
    assert_eq!(chord, Some(Command::FilterFiles));
    h.app.interface.set_sidebar_open(false);
    h.app.apply_panels(&mut h.root, false);
    assert!(!h.app.visible_panels().0);
    h.app.command(&mut h.root, Command::FilterFiles).expect("команда обработана");
    assert!(h.app.visible_panels().0, "сайдбар не открылся");
    assert_eq!(h.root.focused_widget(), Some(field(&h)), "поиск по дереву не получил фокус");
}

#[test]
fn on_a_phone_the_tree_search_command_opens_the_drawer_with_the_search_focused() {
    let mut h = super::adaptive::at_width(360.0);
    assert!(!h.app.visible_panels().0);
    h.app.command(&mut h.root, Command::FilterFiles).expect("команда обработана");
    assert_eq!(h.app.interface.screen().drawer, Some(Side::Sidebar), "шторка с деревом не открылась");
    assert_eq!(h.root.focused_widget(), Some(field(&h)), "поиск по дереву не получил фокус");
}

#[test]
fn the_guide_of_an_open_folder_runs_through_the_gaps_between_rows() {
    let (_vault, mut h) = start();
    let folder = bounds(&h, h.app.tree.row_id("Проекты").unwrap());
    h.click(folder.center().x, folder.center().y);
    assert!(h.wait_for(|h| names(h).len() == 5), "{:?}", names(&h));
    let first = bounds(&h, h.app.tree.row_id("Заметка").unwrap());
    let x = (first.x0 + size::SIDEBAR_ITEM_PADDING + size::SIDEBAR_ICON_SIZE / 2.0) as usize;
    let pixels = pixels(&mut h);
    for y in [folder.y1 + 1.0, first.y1 + 1.0] {
        let row = y as usize * W as usize;
        assert_ne!(pixels[row + x], pixels[row + x + 4], "линия рвётся в зазоре на y {y}");
    }
}

#[test]
fn an_empty_tab_has_the_background_of_a_note() {
    let mut h = Harness::new();
    let note = h.write_note("Заметка.md", "");
    h.open(note);
    let sample = |h: &mut Harness| pixels(h)[H as usize * 3 / 4 * W as usize + W as usize / 2] & 0xff_ffff;
    let page = sample(&mut h);
    h.app.new_tab(&mut h.root);
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(format!("{:06x}", sample(&mut h)), format!("{page:06x}"), "пустая вкладка другого цвета");
}
