use aquilum_core::settings::models::AppConfig;
use masonry::app::RenderRoot;

use crate::app::{App, Popup};
use crate::reader::page;
use crate::ui::keymap::Command;
use crate::ui::reader::ReaderView;
use crate::ui::viewer::Viewer;
use crate::ui::settings::schema::{FONT_SIZES, READER_FLOWS};

const FONT_STEP: u32 = 2;

pub fn reader_settings(config: &AppConfig, wide: bool) -> page::Settings {
    let r = &config.reader;
    page::Settings {
        family: r.font.font_family.clone(),
        size: r.font.font_size_base as f32,
        weight: r.font.font_weight as f32,
        line_height: r.line_height,
        justify: r.justify,
        hyphenate: r.hyphenate,
        max_width_ch: r.max_width_ch,
        margin: f64::from(r.margin_px),
        scrolled: r.flow == READER_FLOWS[1],
        wide,
    }
}

impl App {
    pub(super) fn switch_flow(&mut self, root: &mut RenderRoot) {
        let mut config = self.workspace.core.settings.get_config();
        let ribbon = config.reader.flow == READER_FLOWS[1];
        config.reader.flow = READER_FLOWS[usize::from(!ribbon)].to_owned();
        self.save_reader_settings(root, config);
    }

    fn save_reader_settings(&self, root: &mut RenderRoot, config: AppConfig) {
        if let Err(error) = self.workspace.core.settings.update_config(config) {
            report!("настройки читалки не сохранены: {error}");
        }
        self.apply_reader_settings(root);
    }

    fn zoom_book(&mut self, root: &mut RenderRoot, command: Command) {
        let mut config = self.workspace.core.settings.get_config();
        let size = config.reader.font.font_size_base;
        config.reader.font.font_size_base = match command {
            Command::ZoomIn => size + FONT_STEP,
            Command::ZoomOut => size.saturating_sub(FONT_STEP),
            _ => AppConfig::default().reader.font.font_size_base,
        }
        .clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        if config.reader.font.font_size_base == size {
            return;
        }
        self.save_reader_settings(root, config);
    }

    pub(in crate::app) fn apply_reader_settings(&self, root: &mut RenderRoot) {
        if let Some(state) = &self.reader {
            let settings = reader_settings(&self.workspace.core.settings.get_config(), self.interface.wide());
            state.view.edit(root, |mut v| ReaderView::set_settings(&mut v, settings));
        }
    }

    pub(in crate::app) fn poll_reader(&mut self, root: &mut RenderRoot) {
        let Some(state) = &mut self.reader else { return };
        if let Some(loaded) = state.view.edit(root, |mut v| ReaderView::poll_pdf(&mut v)).flatten().filter(|&n| n > 0) {
            state.total = loaded;
        }
    }

    pub(in crate::app) fn drop_reader_frames(&self, root: &mut RenderRoot) {
        if let Some(state) = &self.reader {
            state.view.edit(root, |mut v| ReaderView::trim_pdf(&mut v));
        }
    }

    pub fn reader_zoom(&mut self, root: &mut RenderRoot, command: Command) -> bool {
        if let Some(Popup::Viewer { layer }) = self.popup {
            root.edit_widget(layer, |mut v| Viewer::zoom_by(&mut v.downcast(), command));
            return true;
        }
        if let Some(shown) = &self.viewer {
            return shown.view.edit(root, |mut v| Viewer::zoom_by(&mut v, command)).is_some();
        }
        let Some(state) = &self.reader else { return false };
        if state.view.get(root).is_some_and(|v| v.inner().is_pdf()) {
            return state.view.edit(root, |mut v| ReaderView::pdf_zoom(&mut v, command)).unwrap_or(false);
        }
        self.zoom_book(root, command);
        true
    }
}
