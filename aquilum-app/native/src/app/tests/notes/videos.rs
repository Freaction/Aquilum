use super::*;
use crate::ui::editor::resolve::Resolver;

#[test]
fn a_video_reopened_at_once_starts_where_it_was_just_left() {
    let mut h = Harness::new();
    let note = h.write_note("Урок.md", "![](<Видео/Урок 1.mp4>)\n");
    h.open(note);
    let embeds = h.app.embeds.clone().unwrap();
    let video = h.vault.path().join("Видео").join("Урок 1.mp4");
    let (release, held) = std::sync::mpsc::channel::<()>();
    crate::disk::run(move || {
        let _ = held.recv();
    });
    (embeds.video_memory(&video).unwrap().keep)(812.7, true);
    let again = embeds.video_memory(&video).unwrap();
    assert!(again.start.try_recv().is_err(), "пока очередь занята, ответа нет");
    release.send(()).unwrap();
    assert_eq!(again.start.recv().unwrap(), 812.7, "чтение встаёт в очередь после записи");
    let own = h.vault.path().join(".aquilum").join("progress").join(format!("{}.json", h.app.workspace.core.history.device()));
    assert!(std::fs::read_to_string(own).unwrap().contains("\"видео/урок 1.mp4\""));
}
