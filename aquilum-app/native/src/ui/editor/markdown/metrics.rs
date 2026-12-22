use masonry::core::BrushIndex;
use masonry::parley::{FontFamily, Layout};

pub const LIST_START: f64 = 12.0;
pub const LIST_LEVEL: f64 = 24.0;
pub const QUOTE_BAR: f64 = 3.0;
pub const QUOTE_INSET: f64 = 2.0;
pub const BULLET: f64 = 5.0;
pub(super) const INLINE_CODE_PADDING: f32 = 4.0;
pub(super) const TAG_PADDING: f32 = 6.0;
pub(super) const COLLAPSED: f32 = 0.001;
pub const CHECKBOX: f32 = 20.0;
pub(super) const CHECKBOX_RADIUS: f64 = 6.0;
pub(super) const BOX_CHARS: usize = 3;
pub(super) const TAB_SIZE: f32 = 4.0;
pub(super) const SCRIPT: f32 = 0.75;
pub(super) const WARNING_ICON: f32 = 0.875;
pub(super) const WARNING_GAP: f32 = 0.25;
pub(super) const WARNING_BASELINE: f32 = 0.8;
pub(super) const WARNING_STROKE: f64 = 2.0;
pub(super) const H1: f32 = 24.0 / 14.0;
pub(super) const H2: f32 = 16.0 / 14.0;

#[derive(Clone, Copy, PartialEq)]
pub struct Smart {
    pub links: bool,
    pub dashes: bool,
    pub callouts: bool,
    pub tags: bool,
    pub numbers: bool,
    pub wrap: bool,
    pub matches: bool,
    pub spelling: bool,
}

impl Default for Smart {
    fn default() -> Self {
        Self { links: true, dashes: true, callouts: true, tags: true, numbers: true, wrap: false, matches: false, spelling: true }
    }
}

impl Smart {
    pub fn from_config(config: &aquilum_core::settings::models::AppConfig) -> Self {
        let editor = &config.editor;
        Self {
            links: editor.auto_link_title,
            dashes: editor.smart_dashes,
            callouts: editor.list_callouts,
            tags: editor.colored_tags,
            numbers: editor.code_line_numbers,
            wrap: editor.code_wrap,
            matches: editor.selection_matches,
            spelling: config.spelling.check,
        }
    }
}

#[derive(Clone)]
pub struct Fonts {
    pub size: f32,
    pub mono: FontFamily<'static>,
    pub ch: f32,
    pub mark: f32,
    pub space: f32,
    pub line: f32,
    pub digits: std::sync::Arc<Vec<Layout<BrushIndex>>>,
    pub smart: Smart,
}

impl Fonts {
    pub fn new(size: f32, smart: Smart) -> Fonts {
        Fonts { size, mono: crate::ui::theme::editor_font("iA Writer Mono"), ch: 0.0, mark: 0.0, space: 0.0, line: 0.0, digits: Default::default(), smart }
    }
}
