mod graph;
mod update;
mod metadata;
mod screen;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use graph::GraphPrefs;
pub use screen::{Screen, WidthClass, drawer_width};

pub const MIN_SCALE: f64 = 0.7;
pub const MAX_SCALE: f64 = 1.5;
pub const SCALE_STEP: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Sidebar,
    Panel,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Widths {
    sidebar: Option<f64>,
    panel: Option<f64>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct State {
    scale: f64,
    sidebar_open: bool,
    right_open: bool,
    widths: Widths,
    panel_mode: Option<String>,
    analysis_method: Option<String>,
    settings_section: Option<String>,
    metadata_expanded: Vec<String>,
    focus_mode: bool,
    wide: bool,
    graph: GraphPrefs,
    dismissed_update: Option<String>,
    heights: BTreeMap<String, f64>,
}

impl Default for State {
    fn default() -> Self {
        State {
            scale: 1.0,
            sidebar_open: true,
            right_open: true,
            widths: Widths::default(),
            panel_mode: None,
            analysis_method: None,
            settings_section: None,
            metadata_expanded: Vec::new(),
            focus_mode: false,
            wide: false,
            graph: GraphPrefs::default(),
            dismissed_update: None,
            heights: BTreeMap::new(),
        }
    }
}

pub struct Interface {
    path: PathBuf,
    state: State,
    screen: Screen,
}

impl Interface {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("interface.json");
        let mut state = crate::state_file::load::<State>(&path).unwrap_or_default();
        if !(MIN_SCALE..=MAX_SCALE).contains(&state.scale) {
            state.scale = 1.0;
        }
        Interface { path, state, screen: Screen::default() }
    }

    pub fn right_open(&self) -> bool {
        self.state.right_open
    }

    pub fn set_right_open(&mut self, open: bool) {
        self.state.right_open = open;
        self.save();
    }

    pub fn panel_mode(&self) -> Option<&str> {
        self.state.panel_mode.as_deref()
    }

    pub fn set_panel_mode(&mut self, mode: &str) {
        self.state.panel_mode = Some(mode.to_owned());
        self.save();
    }

    pub fn analysis_method(&self) -> Option<&str> {
        self.state.analysis_method.as_deref()
    }

    pub fn set_analysis_method(&mut self, method: &str) {
        self.state.analysis_method = Some(method.to_owned());
        self.save();
    }

    pub fn settings_section(&self) -> Option<&str> {
        self.state.settings_section.as_deref()
    }

    pub fn set_settings_section(&mut self, section: &str) {
        if self.state.settings_section.as_deref() != Some(section) {
            self.state.settings_section = Some(section.to_owned());
            self.save();
        }
    }

    pub fn scale(&self) -> f64 {
        self.state.scale
    }

    pub fn set_scale(&mut self, scale: f64) -> bool {
        let next = ((scale * 100.0).round() / 100.0).clamp(MIN_SCALE, MAX_SCALE);
        if next == self.state.scale {
            return false;
        }
        self.state.scale = next;
        self.save();
        true
    }

    pub fn sidebar_open(&self) -> bool {
        self.state.sidebar_open
    }

    pub fn set_sidebar_open(&mut self, open: bool) {
        self.state.sidebar_open = open;
        self.save();
    }

    pub fn focus_mode(&self) -> bool {
        self.state.focus_mode && !self.screen.compact
    }

    pub fn set_focus_mode(&mut self, focus: bool) {
        self.state.focus_mode = focus;
        self.save();
    }

    pub fn wide(&self) -> bool {
        self.state.wide
    }

    pub fn set_wide(&mut self, wide: bool) {
        self.state.wide = wide;
        self.save();
    }

    pub fn width(&self, side: Side) -> Option<f64> {
        let widths = &self.state.widths;
        match side {
            Side::Sidebar => widths.sidebar,
            Side::Panel => widths.panel,
        }
        .filter(|width| width.is_finite() && *width > 0.0)
    }

    pub fn set_width(&mut self, side: Side, width: Option<f64>) {
        let widths = &mut self.state.widths;
        *match side {
            Side::Sidebar => &mut widths.sidebar,
            Side::Panel => &mut widths.panel,
        } = width;
        self.save();
    }

    pub fn heights(&self) -> &BTreeMap<String, f64> {
        &self.state.heights
    }

    pub fn set_height(&mut self, name: &str, height: f64) {
        self.state.heights.insert(name.to_owned(), height);
        self.save();
    }

    fn save(&self) {
        let (path, state) = (self.path.clone(), self.state.clone());
        crate::disk::run(move || crate::state_file::save(&path, &state, "состояние интерфейса"));
    }
}
