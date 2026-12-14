use std::time::Duration;

use masonry::core::{NewWidget, WindowEvent};
use masonry::kurbo::Point;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use masonry::widgets::Flex;

use super::Scene;
use crate::i18n::{t, t_with};
use crate::ui::icons::{self, Icon};
use crate::ui::progress::{Progress, Task};
use crate::ui::snapshot::open;

fn task(icon: Icon, title: String, detail: &str, percent: Option<f64>, note: String, hint: &str) -> Task {
    Task { icon, title, detail: t(detail), percent, note, hint: hint.to_owned() }
}

pub(super) fn snapshots(scene: &Scene) {
    crate::render::live::freeze(Some(crate::ui::motion::LOOP));
    let update = || t_with("update.plate", &[("version", "0.3.49")]);
    let size = t_with("update.size", &[("done", "24,4 МБ"), ("total", "58,1 МБ")]);
    let left = t_with("update.left", &[("time", "0:08")]);
    let plates = [
        ("progress-download", task(icons::DOWNLOAD, update(), "update.downloading", Some(42.0), size, &left)),
        ("progress-install", task(icons::REFRESH_CW, update(), "update.applying", Some(100.0), t("update.willOpen"), "")),
        ("progress-pdf", Task { detail: "Созвон с командой.pdf".into(), ..task(icons::FILE_TEXT, t("pdfExport.title"), "", None, t("pdfExport.collecting"), "") }),
    ];
    for (name, plate) in plates {
        let (mut root, _tree) = scene.shell();
        root.add_layer(Progress::overlay(plate), Point::ORIGIN);
        let _ = root.redraw();
        for _ in 0..3 {
            root.handle_window_event(WindowEvent::AnimFrame(Duration::from_secs(1)));
        }
        scene.save(&mut root, name);
    }
    let index = task(icons::SEARCH, t("search.index"), "search.indexing", None, t_with("search.indexingHint", &[("count", "1 240")]), "");
    let sheet = Flex::column().main_axis_alignment(MainAxisAlignment::Center).cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(Progress::inline(index));
    let mut root = open(NewWidget::new(sheet).erased(), 0.5, 1.0);
    scene.save(&mut root, "progress-index");
    crate::render::live::freeze(None);
}
