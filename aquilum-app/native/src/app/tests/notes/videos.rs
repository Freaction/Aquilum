use super::*;
use crate::ui::editor::resolve::Resolver;

#[test]
fn a_video_reopened_at_once_starts_where_it_was_just_left() {
    let mut h = Harness::new();
    let note = h.write_note("Урок.md", "![](<Видео/Урок 1.mp4>)\n");
    h.open(note);
    let embeds = h.app.embeds.clone().unwrap();
    let video = h.vault.path().join("Видео").join("Урок 1.mp4");
    std::fs::create_dir_all(video.parent().unwrap()).unwrap();
    std::fs::write(&video, "кадры").unwrap();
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
    assert!(std::fs::read_to_string(own).unwrap().contains(&aquilum_core::progress::key(&video).unwrap()));
}

#[test]
fn a_photo_and_a_video_open_on_the_whole_screen_the_same_way_and_leave_with_escape_or_back() {
    use crate::ui::editor::resolve::Request;
    let mut h = Harness::new();
    let note = h.write_note("Урок.md", "![](<Видео/Урок 1.mp4>)
");
    h.open(note);
    let editor = h.app.editor_id().unwrap();
    let video = h.vault.path().join("Видео").join("Урок 1.mp4");
    let pixel = masonry::peniko::ImageData {
        data: masonry::peniko::Blob::new(std::sync::Arc::new([0u8, 0, 0, 255])),
        format: masonry::peniko::ImageFormat::Rgba8,
        alpha_type: masonry::peniko::ImageAlphaType::Alpha,
        width: 1,
        height: 1,
    };
    let back = |h: &mut Harness| h.app.back(&mut h.root);
    for request in [Request::View(masonry::peniko::ImageBrush::new(pixel), None), Request::Watch { video, editor }] {
        for leave in [Harness::escape as fn(&mut Harness) -> Outcome, back] {
            h.app.on_editor_request(&mut h.root, request.clone());
            let Some(Popup::Viewer { layer }) = &h.app.popup else { panic!("просмотр не открылся: {request:?}") };
            let layer = *layer;
            leave(&mut h);
            assert!(!matches!(h.app.popup, Some(Popup::Viewer { .. })), "просмотр закрыт");
            assert!(h.root.get_widget(layer).is_none(), "слой просмотра убран");
        }
    }
}
