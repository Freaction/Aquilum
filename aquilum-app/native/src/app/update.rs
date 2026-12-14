use std::time::Instant;

use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::Point;

use super::App;
use super::confirm::Confirmed;
use crate::i18n::{t, t_with};
use crate::ui::icons;
use crate::ui::progress::{Progress, Task};
use crate::ui::settings::schema::format_size;
use crate::ui::update::{UpdateBar, update_bar};
use crate::ui::widgets::{Pressed, Slot};
use crate::updater::Status;

#[derive(Default)]
pub(super) struct UpdateView {
    shown: Option<(Status, bool)>,
    began: Option<Instant>,
    pub(super) splash: Option<WidgetId>,
    pub(super) bar: Option<(String, UpdateBar)>,
    pub(super) exporting: Option<WidgetId>,
    #[cfg(any(target_os = "android", test))]
    pub(super) sharing: Option<WidgetId>,
}

impl App {
    pub(super) fn on_update(&mut self, root: &mut RenderRoot) {
        let status = self.updater.status();
        // Во время диктовки обновление качается молча и ставится после «Стопа»: заставка закрыла бы окно.
        let waiting = self.spoken.active();
        if self.update.shown.as_ref() != Some(&(status.clone(), waiting)) {
            self.update.shown = Some((status.clone(), waiting));
            let task = |icon, version: &str, detail, percent, note, hint| Task { icon, title: t_with("update.plate", &[("version", version)]), detail: t(detail), percent: Some(percent), note, hint };
            let shown = match &status {
                _ if waiting => None,
                Status::Downloading { version, done, total } => Some(match total.filter(|total| *total > 0) {
                    Some(total) => {
                        let seconds = self.update.began.get_or_insert_with(Instant::now).elapsed().as_secs_f64();
                        let left = (*done > 0 && seconds >= 1.0).then(|| seconds * (total - done) as f64 / *done as f64);
                        let hint = left.map_or_else(String::new, |left| t_with("update.left", &[("time", &crate::dates::clock(left))]));
                        let note = t_with("update.size", &[("done", &format_size(*done)), ("total", &format_size(total))]);
                        task(icons::DOWNLOAD, version, "update.downloading", *done as f64 * 100.0 / total as f64, note, hint)
                    }
                    None => Task { percent: None, ..task(icons::DOWNLOAD, version, "update.downloading", 0.0, t("update.preparing"), String::new()) },
                }),
                Status::Ready(version) | Status::Installing(version) => Some(task(icons::REFRESH_CW, version, "update.applying", 100.0, t("update.willOpen"), String::new())),
                _ => None,
            };
            if !matches!(status, Status::Downloading { .. }) {
                self.update.began = None;
            }
            splash(root, &mut self.update.splash, shown);
            if let Status::ManualRequired { version, url } = &status {
                self.show_manual_update_dialog(root, version, url);
            }
            self.show_update_bar(root);
            self.refresh_section(root, crate::ui::settings::schema::Section::System);
        }
        if !waiting && let Some((version, url, payload)) = self.updater.take_ready() {
            let _ = root.redraw();
            let mut closed = false;
            self.updater.record_attempt(&version, &url);
            match crate::updater::apply(&payload, || {
                self.finish_dictation(root);
                self.shutdown();
                closed = true;
            }) {
                Ok(()) => self.updater.handed_off(),
                Err(error) => {
                    report!("обновление не установлено: {error}");
                    if closed {
                        std::process::exit(1);
                    }
                    self.updater.fail(error);
                }
            }
        }
    }

    pub(super) fn show_update_bar(&mut self, root: &mut RenderRoot) {
        let offer = match self.updater.status() {
            Status::Available(release) if !self.interface.update_dismissed(&release.version) => Some(release.version),
            _ => None,
        };
        let Some(chrome) = &self.chrome else { return };
        if self.spoken.notice_shown() || offer.as_ref() == self.update.bar.as_ref().map(|(version, _)| version) {
            return;
        }
        self.update.bar = match offer {
            Some(version) => {
                let (bar, ids) = update_bar(&version);
                chrome.notice.edit(root, |mut slot| Slot::set_child(&mut slot, bar.erased()));
                Some((version, ids))
            }
            None => {
                chrome.notice.edit(root, |mut slot| Slot::clear(&mut slot));
                None
            }
        };
    }

    pub(super) fn on_update_bar(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> bool {
        let Some((version, bar)) = &self.update.bar else { return false };
        if action.downcast_ref::<Pressed>().is_none() || ![bar.install, bar.close].contains(&id) {
            return false;
        }
        if id == bar.install {
            self.updater.install();
        } else {
            let version = version.clone();
            self.interface.dismiss_update(&version);
            self.show_update_bar(root);
        }
        true
    }

    pub(in crate::app) fn show_manual_update_dialog(&mut self, root: &mut RenderRoot, version: &str, url: &str) {
        let description = t_with("update.manualDesc", &[("version", version)]);
        self.ask(root, Confirmed::ManualUpdate(url.to_owned()), &t("update.manualTitle"), &description, &t("common.close"), &t("update.download"));
    }
}

/// Заставка ожидания в своём слое: показать, обновить или убрать (`None`). Её показывают загрузка обновления и «Поделиться».
pub(super) fn splash(root: &mut RenderRoot, layer: &mut Option<WidgetId>, shown: Option<Task>) {
    match (shown, *layer) {
        (Some(task), Some(id)) => {
            root.edit_widget(id, |mut w| Progress::set(&mut w.downcast(), task));
        }
        (Some(task), None) => {
            let widget = Progress::overlay(task);
            *layer = Some(widget.id());
            root.add_layer(widget, Point::ORIGIN);
        }
        (None, Some(id)) => {
            root.remove_layer(id);
            *layer = None;
        }
        (None, None) => {}
    }
}
