use std::time::Duration;

use masonry::app::RenderRoot;
use masonry::core::WindowEvent;

use super::{Progress, Task};

#[test]
fn only_the_wave_keeps_redrawing_and_only_while_motion_is_on() {
    for (percent, motion, moving) in [(None, true, true), (None, false, false), (Some(40.0), true, false)] {
        crate::ui::motion::set(motion);
        let task = Task { icon: crate::ui::icons::DOWNLOAD, title: "Update".into(), detail: "Downloading".into(), percent, note: String::new(), hint: String::new() };
        let mut root = RenderRoot::new(Progress::overlay(task).erased(), |_| {}, crate::test_dir::options(400, 300, 1.0));
        let _ = root.redraw();
        for _ in 0..10 {
            root.handle_window_event(WindowEvent::AnimFrame(Duration::from_millis(100)));
        }
        assert_eq!(root.needs_anim(), moving, "{percent:?}, motion {motion}");
    }
    crate::ui::motion::set(true);
}
