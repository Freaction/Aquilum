use std::sync::Arc;

use super::images::{FakeMedia, editor_with_images};
use super::support::{TAG, drag, tap_touch, text, unfocused};
use crate::ui::editor::TextEditor;
use crate::ui::editor::resolve::{Book, Fetch, Grid, Media, Request, Resolver};

struct FakeVideo;

impl Resolver for FakeVideo {
    fn dataview(&self, query: &str) -> (Fetch<Grid>, u64) {
        FakeMedia.dataview(query)
    }
    fn media(&self, source: &str, wiki: bool, _width: Option<f64>) -> (Fetch<Media>, u64) {
        let (Fetch::Ready(poster), stamp) = FakeMedia.media(source, wiki, None) else { unreachable!() };
        (Fetch::Ready(Media { video: true, ..poster }), stamp)
    }
    fn book(&self, target: &str) -> (Fetch<Book>, u64) {
        FakeMedia.book(target)
    }
    fn request(&self, _request: Request) {}
}

#[test]
fn a_video_has_no_resize_grip_and_keeps_the_width_from_its_link() {
    let mut images = unfocused(editor_with_images("![](a.png)\nтекст"), 600, 400);
    tap_touch(&mut images, 300.0, 100.0);
    let grip = images.get_widget_with_tag(TAG).unwrap().inner().image_grip().expect("у картинки ручка есть");
    let mut root = unfocused(TextEditor::new("![300](a.mp4)\nтекст").markdown().with_resolver(Some(Arc::new(FakeVideo))), 600, 400);
    let from = (grip.center().x, grip.center().y);
    drag(&mut root, from, (from.0 + 50.0, from.1));
    assert_eq!(text(&root), "![300](a.mp4)\nтекст");
}
