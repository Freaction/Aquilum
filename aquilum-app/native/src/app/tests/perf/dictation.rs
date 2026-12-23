use super::*;

use std::time::{Duration, Instant};

use aquilum_core::speech::Update;

fn scrolling(b: &mut Bench, speak: bool) -> (Duration, Duration) {
    let (mut total, mut worst) = (Duration::ZERO, Duration::ZERO);
    let frames = 60u32;
    for i in 0..frames {
        let t = Instant::now();
        if speak && i % 6 == 0 {
            let said = if i % 24 == 18 { Update::Final("Готовая фраза.".into()) } else { Update::Draft(format!("черновик {}", "слово ".repeat(i as usize / 6))) };
            b.h.app.dictation.hear(crate::dictation::Phase::Listening, vec![(None, said)]);
            b.h.app.on_dictation(&mut b.h.root);
        }
        let dy = if i < frames / 2 { -7.0 } else { 7.0 };
        b.h.scroll((f64::from(b.w) / 2.0, f64::from(b.hh) / 2.0), b.scale, (0.0, dy));
        b.h.deliver();
        b.timed(false);
        let spent = t.elapsed();
        (total, worst) = (total + spent, worst.max(spent));
    }
    (total / frames, worst)
}

#[test]
#[ignore]
fn scrolling_while_dictating() {
    for (name, words) in [("короткий абзац", 40), ("абзац на 1000 слов", 1000), ("абзац на 6000 слов", 6000)] {
        let vault = crate::test_dir::tempdir();
        let note = vault.path().join("диктовка.md");
        let long = "слово за словом ".repeat(words / 3);
        std::fs::write(&note, format!("{}\n\n{long}\n\n{}", dense_body(200), dense_body(200))).unwrap();
        let mut b = Bench::start(Some(vault.path()));
        b.h.open(note);
        b.timed(true);
        let place = b.h.body_text().find(&long).unwrap() + long.trim_end().len();
        let quiet = scrolling(&mut b, false);
        let body = b.h.app.note_ids.as_ref().unwrap().body;
        body.edit(&mut b.h.root, |mut editor| crate::ui::editor::TextEditor::select_byte_range(&mut editor, place, place));
        b.h.app.dictate_here(&mut b.h.root);
        body.edit(&mut b.h.root, |mut editor| crate::ui::editor::TextEditor::select_byte_range(&mut editor, 0, 0));
        let far = scrolling(&mut b, true);
        b.h.app.reveal(&mut b.h.root, place, false);
        b.h.settle();
        b.timed(true);
        let near = scrolling(&mut b, true);
        eprintln!("{name}: кадр прокрутки средний и худший: без диктовки {quiet:.1?}, место далеко {far:.1?}, место на экране {near:.1?}");
    }
}
