use masonry::peniko::{Brush, BrushRef, Color};

use super::super::markdown;
use super::panel;
use super::shade::{Look, Shade};
use crate::ui::theme;

pub(super) fn level(tone: panel::Tone, step: u16) -> Color {
    let tm = theme::palette();
    let row = match tone {
        panel::Tone::Accent => [tm.blue_100, tm.blue_200, tm.blue_300, tm.blue_400, tm.blue_500, tm.blue_600, tm.blue_700, tm.blue_800],
        panel::Tone::Info => [tm.teal_100, tm.teal_200, tm.teal_300, tm.teal_400, tm.teal_500, tm.teal_600, tm.teal_700, tm.teal_800],
        panel::Tone::Success => [tm.green_100, tm.green_200, tm.green_300, tm.green_400, tm.green_500, tm.green_600, tm.green_700, tm.green_800],
        panel::Tone::Warning => [tm.amber_100, tm.amber_200, tm.amber_300, tm.amber_400, tm.amber_500, tm.amber_600, tm.amber_700, tm.amber_800],
        panel::Tone::Danger => [tm.red_100, tm.red_200, tm.red_300, tm.red_400, tm.red_500, tm.red_600, tm.red_700, tm.red_800],
        panel::Tone::Idea => [tm.purple_100, tm.purple_200, tm.purple_300, tm.purple_400, tm.purple_500, tm.purple_600, tm.purple_700, tm.purple_800],
        panel::Tone::Surface => [tm.gray_100, tm.gray_200, tm.gray_300, tm.gray_400, tm.gray_500, tm.gray_600, tm.gray_700, tm.gray_800],
    };
    row[usize::from(step / 100).clamp(1, 8) - 1]
}

pub(super) fn tune(tone: panel::Tone) -> (f64, u16) {
    match tone {
        panel::Tone::Accent => (0.46, 400),
        panel::Tone::Warning => (0.40, 300),
        panel::Tone::Idea | panel::Tone::Surface => (0.32, 300),
        _ => (0.40, 400),
    }
}

pub(super) fn ink(tone: panel::Tone) -> masonry::core::BrushIndex {
    markdown::hue_ink(slot(tone), true)
}

pub(super) fn tint(tone: panel::Tone) -> masonry::core::BrushIndex {
    markdown::hue_ink(slot(tone), false)
}

fn slot(tone: panel::Tone) -> usize {
    match tone {
        panel::Tone::Accent => 0,
        panel::Tone::Info => 1,
        panel::Tone::Success => 2,
        panel::Tone::Warning => 3,
        panel::Tone::Danger => 4,
        panel::Tone::Idea => 5,
        panel::Tone::Surface => 6,
    }
}

pub(super) fn vivid(tone: panel::Tone) -> Color {
    level(tone, 500)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tone {
    Divider,
    Accent,
    AccentSubtle,
    CoverBg,
    Editor,
    Edge,
    Grid,
    Plot,
    Border,
    Panel(panel::Tone),
    Ink(panel::Tone),
    Solid(panel::Tone),
    Faint(panel::Tone),
    Fade(panel::Tone),
    Role(panel::Tone, Look),
}

impl Tone {
    pub fn color(self) -> Color {
        let tm = theme::current();
        match self {
            Tone::Divider => tm.block_divider,
            Tone::Accent => tm.bg_accent,
            Tone::AccentSubtle => tm.bg_accent_subtle,
            Tone::CoverBg => tm.book_callout_cover_bg,
            Tone::Editor => tm.editor_bg,
            Tone::Edge => tm.icon_secondary,
            Tone::Grid => tm.border_subtle,
            Tone::Plot => tm.diagram_plot,
            Tone::Border => tm.border_default,
            Tone::Panel(tone) | Tone::Ink(tone) | Tone::Solid(tone) | Tone::Faint(tone) | Tone::Fade(tone) | Tone::Role(tone, _) => vivid(tone),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Paint {
    Text,
    Fixed(Color),
    Tone(Tone),
    Shade(Shade),
}

impl Paint {
    pub fn brush(self, palette: &[Brush]) -> BrushRef<'_> {
        match self {
            Paint::Text => BrushRef::from(&palette[markdown::TEXT.0]),
            Paint::Fixed(color) => BrushRef::from(color),
            Paint::Tone(tone) => BrushRef::from(tone.color()),
            Paint::Shade(shade) => BrushRef::from(vivid(shade.hue)),
        }
    }
}
