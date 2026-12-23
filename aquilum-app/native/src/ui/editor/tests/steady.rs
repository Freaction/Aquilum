use std::time::Duration;

use masonry::app::RenderRoot;
use masonry::core::{ScrollDelta, WindowEvent};

use super::support::{PAGE, TAG, click, edit, scrolled, turned};
use crate::ui::editor::TextEditor;
use crate::ui::scroll::ScrollArea;

const HEIGHT: f64 = 300.0;

fn lines(count: usize) -> String {
    (0..count).map(|i| format!("Абзац {i}\n")).collect()
}

fn page(text: &str, offset: f64) -> RenderRoot {
    let mut root = scrolled(TextEditor::windowed(crop::Rope::from(text)).markdown().past_end(200.0), 400, HEIGHT as u32);
    jump(&mut root, offset);
    jump(&mut root, offset);
    root
}

fn jump(root: &mut RenderRoot, offset: f64) {
    root.edit_widget_with_tag(PAGE, |mut page| ScrollArea::set_offset(&mut page, offset));
    let _ = root.redraw();
}

fn turn(root: &mut RenderRoot, lines: f32) {
    turned(root, (200.0, 150.0), ScrollDelta::LineDelta(0.0, lines));
}

fn offset(root: &RenderRoot) -> f64 {
    root.get_widget_with_tag(PAGE).unwrap().inner().offset()
}

fn shown_at(root: &RenderRoot, byte: usize) -> f64 {
    row_at(root, byte, 0)
}

fn row_at(root: &RenderRoot, byte: usize, typed: usize) -> f64 {
    let w = root.get_widget_with_tag(TAG).unwrap();
    w.ctx().window_transform().translation().y + w.inner().caret_at(byte, typed, masonry::parley::Affinity::Downstream).y0
}

fn speech_at(root: &RenderRoot) -> f64 {
    let w = root.get_widget_with_tag(TAG).unwrap();
    w.ctx().window_transform().translation().y + w.inner().speech_end().unwrap().y1
}

fn run(root: &mut RenderRoot, frames: usize, place: impl Fn(&RenderRoot) -> f64, mut change: impl FnMut(&mut RenderRoot, usize)) -> Vec<f64> {
    (0..frames)
        .map(|frame| {
            change(root, frame);
            root.handle_window_event(WindowEvent::AnimFrame(Duration::from_millis(8)));
            let _ = root.redraw();
            place(root)
        })
        .collect()
}

fn close(one: &[f64], other: &[f64], why: &str) {
    assert!(one.iter().zip(other).all(|(a, b)| (a - b).abs() < 1.0), "{why}:\n{one:.1?}\n{other:.1?}");
}

fn draft(root: &mut RenderRoot, text: &str) {
    edit(root, |editor| TextEditor::preview_dictation(editor, text));
}

#[test]
fn drafts_on_screen_do_not_break_the_wheel() {
    let text = lines(300);
    let place = text.find("Абзац 140").unwrap() + "Абзац 140".len();
    let start = || {
        let mut root = page(&text, 2600.0);
        assert!((0.0..HEIGHT).contains(&shown_at(&root, place)), "место диктовки не на экране");
        edit(&mut root, |editor| TextEditor::dictate_at(editor, place..place));
        turn(&mut root, 1.0);
        root
    };
    let calm = run(&mut start(), 30, offset, |_, _| {});
    let said = run(&mut start(), 30, offset, |root, frame| {
        if frame % 3 == 0 {
            draft(root, &"а".repeat(1 + frame / 3));
        }
    });
    close(&said, &calm, "черновик сбил прокрутку колесом");
}

#[test]
fn a_phrase_far_below_in_the_same_paragraph_does_not_throw_the_page_down() {
    let text = "слово ".repeat(3000);
    let mut root = page(&text, 1500.0);
    edit(&mut root, |editor| TextEditor::dictate_at(editor, text.len()..text.len()));
    let before = offset(&root);
    for i in 0..5 {
        edit(&mut root, |editor| {
            TextEditor::preview_dictation(editor, "черновик");
            TextEditor::preview_dictation(editor, "черновик дальше");
            TextEditor::dictate(editor, "Фраза.");
            TextEditor::preview_dictation(editor, "новый");
        });
        let _ = root.redraw();
        assert_eq!(offset(&root), before, "страницу бросило вниз на фразе {i}");
    }
}

#[test]
fn the_page_glides_after_growing_speech_and_never_loses_it() {
    let text = lines(100);
    let mut root = page(&text, 1.0e9);
    edit(&mut root, |editor| TextEditor::dictate_at(editor, text.len()..text.len()));
    run(&mut root, 60, offset, |_, _| {});
    let mut said = String::new();
    let trace = run(&mut root, 300, offset, |root, frame| {
        if frame % 5 == 0 && frame < 200 {
            said.push_str("слово за словом ");
            draft(root, &said);
        }
    });
    assert!(trace.windows(2).all(|w| w[1] >= w[0]), "страница пошла назад: {trace:.1?}");
    assert!(trace.last().unwrap() - trace[0] > 60.0, "страница не пошла за речью: {trace:.1?}");
    assert!(trace.windows(2).all(|w| w[1] - w[0] < 12.0), "страница прыгнула за речью: {trace:.1?}");
    assert!(speech_at(&root) <= HEIGHT, "конец речи ушёл за край: {}", speech_at(&root));
}

#[test]
fn scrolling_away_wins_over_growing_speech() {
    let text = lines(100);
    let mut root = page(&text, 1.0e9);
    edit(&mut root, |editor| TextEditor::dictate_at(editor, text.len()..text.len()));
    let mut said = String::new();
    let mut speak = |root: &mut RenderRoot| {
        said.push_str("слово за словом ещё и ещё ");
        draft(root, &said);
    };
    run(&mut root, 40, offset, |root, frame| if frame % 5 == 0 { speak(root) });
    for _ in 0..5 {
        turn(&mut root, 3.0);
    }
    let trace = run(&mut root, 80, offset, |root, frame| if frame % 5 == 0 { speak(root) });
    assert!(trace.windows(2).all(|w| w[1] <= w[0]), "речь потянула страницу обратно: {trace:.1?}");
    assert!(trace[0] - trace.last().unwrap() > 300.0, "страница не ушла вверх: {trace:.1?}");
}

#[test]
fn edits_by_others_do_not_bend_the_wheel() {
    let text = lines(300);
    let mark = text.find("Абзац 145").unwrap();
    for (name, at) in [("ниже", text.find("Абзац 200").unwrap()), ("на экране ниже", text.find("Абзац 148").unwrap()), ("выше", text.find("Абзац 20\n").unwrap())] {
        let start = || {
            let mut root = page(&text, 2600.0);
            turn(&mut root, -2.0);
            root
        };
        let calm = run(&mut start(), 30, |root| shown_at(root, mark), |_, _| {});
        let mut root = start();
        let grown = std::cell::Cell::new(0);
        let seen = run(&mut root, 30, |root| shown_at(root, mark + if at < mark { grown.get() } else { 0 }), |root, frame| {
            if frame % 3 == 0 {
                let line = "чужая строка, которая переносится на вторую и на третью\n";
                edit(root, |editor| TextEditor::apply_external(editor, at..at, line, false));
                grown.set(grown.get() + line.len());
            }
        });
        close(&seen, &calm, &format!("чужая правка {name} сбила прокрутку"));
    }
}

#[test]
fn words_above_the_view_in_the_same_paragraph_keep_the_text_in_place() {
    let text = "слово ".repeat(3000);
    let mut root = page(&text, 1500.0);
    let mark = root.get_widget_with_tag(TAG).map(|w| w.inner().offset_at(w.ctx().window_transform().inverse(), masonry::kurbo::Point::new(5.0, 150.0))).unwrap();
    let before = shown_at(&root, mark);
    let added = "чужое слово ".repeat(40);
    edit(&mut root, |editor| TextEditor::apply_external(editor, 0..0, &added, false));
    let _ = root.redraw();
    let after = shown_at(&root, mark + added.len());
    assert!((after - before).abs() < 30.0, "текст уехал: {before} → {after}");
    edit(&mut root, |editor| TextEditor::dictate_at(editor, 0..0));
    for words in 1..30 {
        let said = "речь ".repeat(words);
        draft(&mut root, &said);
        let _ = root.redraw();
        let now = row_at(&root, mark + added.len(), said.len());
        assert!((now - after).abs() < 30.0, "черновик сдвинул текст: {after} → {now}");
    }
}

#[test]
fn an_outside_edit_does_not_scroll_to_the_open_cell() {
    let text = format!("| а | б |\n| --- | --- |\n| 1 | 2 |\n\n{}", lines(60));
    let mut root = page(&text, 0.0);
    click(&mut root, 60.0, 50.0);
    assert_ne!(root.focused_widget(), Some(super::support::editor_id(&root)), "ячейка не открылась");
    let before = (0..2).map(|_| { jump(&mut root, 700.0); offset(&root) }).last().unwrap();
    root.edit_widget_with_tag(TAG, |mut editor| TextEditor::apply_external(&mut editor, text.len()..text.len(), "ещё", false));
    let _ = root.redraw();
    assert_eq!(offset(&root), before, "чужая правка увела страницу к открытой ячейке");
}
