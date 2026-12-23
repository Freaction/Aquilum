use masonry::app::RenderRoot;
use masonry::core::keyboard::{Modifiers, NamedKey};
use masonry::core::{Ime, TextEvent};

use super::images::editor_with_images;
use super::support::{click, command_key, drag, editor_id, focused, named, paste, press, tap_touch, text, typing};
use crate::ui::editor::TextEditor;

const NOTE: &str = "# Заголовок 🌊\n\n1. первый пункт\n2. второй «пункт»\n\n![48](Files/значок.svg)\n\n| ![100](схема.png) | слово 🙂 | в\\|г |\n| --- | --- | --- |\n| ёж<br>уж | **жирный** | [[Заметка]] |\n\n> цитата\n> ![[рисунок.png]]\n\nконец 👨‍👩‍👧 текста";
const PIECES: [&str; 8] = ["я", "🙂", "\n", "![7](ю.png)", "| ю |", "10. ж\n", "", "**"];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % sides.max(1)
    }
}

fn at_boundary(root: &RenderRoot) -> Result<(), String> {
    let Some(widget) = root.focused_widget().and_then(|id| root.get_widget(id)) else { return Ok(()) };
    let Some(editor) = widget.downcast::<TextEditor>() else { return Ok(()) };
    let (_, text, caret, anchor) = editor.inner().surrounding(None);
    let fits = text.is_char_boundary(caret) && text.is_char_boundary(anchor);
    if fits { Ok(()) } else { Err(format!("каретка {caret}, начало выделения {anchor} в {text:?}")) }
}

fn step(root: &mut RenderRoot, dice: &mut Dice) -> String {
    let point = |dice: &mut Dice| (dice.roll(600) as f64, dice.roll(700) as f64);
    let piece = PIECES[dice.roll(PIECES.len())];
    match dice.roll(12) {
        0 => {
            typing(root, piece);
            format!("набор {piece:?}")
        }
        1 => {
            paste(root, piece);
            format!("вставка {piece:?}")
        }
        2 => {
            let at = point(dice);
            click(root, at.0, at.1);
            format!("щелчок {at:?}")
        }
        3 => {
            let at = point(dice);
            tap_touch(root, at.0, at.1);
            format!("касание {at:?}")
        }
        4 => {
            let (from, to) = (point(dice), point(dice));
            drag(root, from, to);
            format!("протяжка {from:?} {to:?}")
        }
        5 => {
            command_key(root, "z");
            "отмена".into()
        }
        6 => {
            command_key(root, "y");
            "повтор".into()
        }
        7 => {
            let key = [NamedKey::Backspace, NamedKey::Delete, NamedKey::Tab, NamedKey::Enter, NamedKey::ArrowLeft, NamedKey::ArrowDown, NamedKey::Escape][dice.roll(7)];
            let modifiers = if dice.roll(3) == 0 { Modifiers::SHIFT } else { Modifiers::empty() };
            press(root, masonry::core::keyboard::Key::Named(key), modifiers);
            format!("клавиша {key:?} {modifiers:?}")
        }
        8 => {
            let whole = text(root);
            let (a, b) = (whole.floor_char_boundary(dice.roll(whole.len() + 1)), whole.floor_char_boundary(dice.roll(whole.len() + 1)));
            let (from, to) = (a.min(b), whole.floor_char_boundary(a.max(b).min(a.min(b) + 30)));
            root.edit_widget(editor_id(root), |mut editor| TextEditor::apply_external(&mut editor.downcast(), from..to, piece, false));
            let _ = root.redraw();
            format!("правка со стороны {from}..{to} {piece:?}")
        }
        9 => {
            root.handle_text_event(TextEvent::Ime(Ime::Preedit("сло".into(), Some((2, 4)))));
            at_boundary(root).unwrap();
            root.handle_text_event(TextEvent::Ime(Ime::Commit("слово".into())));
            let _ = root.redraw();
            "ввод метода".into()
        }
        10 => {
            let (before_bytes, after_bytes) = (dice.roll(9), dice.roll(9));
            root.handle_text_event(TextEvent::Ime(Ime::DeleteSurrounding { before_bytes, after_bytes }));
            let _ = root.redraw();
            format!("удаление вокруг {before_bytes} {after_bytes}")
        }
        _ => {
            command_key(root, ["a", "b", "x", "d"][dice.roll(4)]);
            "сочетание".into()
        }
    }
}

#[test]
fn the_caret_never_lands_inside_a_letter() {
    for seed in 0..40 {
        let mut dice = Dice(seed);
        let mut root = focused(editor_with_images(NOTE), 600, 700);
        named(&mut root, NamedKey::End);
        let mut steps = Vec::new();
        for _ in 0..60 {
            steps.push(step(&mut root, &mut dice));
            if let Err(wrong) = at_boundary(&root) {
                panic!("игра {seed}: {wrong}\nшаги: {:#?}", &steps[steps.len().saturating_sub(6)..]);
            }
        }
    }
}
