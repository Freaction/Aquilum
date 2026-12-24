mod adaptive;
mod bookmarks;
mod context_menus;
mod vault_safety;
mod damage;
mod dataview_scroll;
mod dialogs;
mod dictation;
mod dictation_away;
mod dictation_hold;
mod dictation_place;
mod dictation_text;
mod external;
mod focus_mode;
mod folder_colors;
mod graph;
mod graph_reset;
mod harness;
mod keys;
#[cfg(feature = "memory-probe")]
mod memory;
mod misc;
mod moves;
mod navigation;
mod note_stats;
mod notes;
mod page_favorites;
mod panels;
mod perf;
mod reader;
mod rename_menus;
mod sending;
mod snapshots;
mod sync_snapshot;
mod support;
mod tab_list;
mod templates;
mod text_files;
mod tree_files;
mod tree_follow;
mod tree_menu;
mod tree_filter;
mod swipe;
mod tree_focus;
mod tree_look;
mod tree_pins;
mod tree_place;
mod tree_toolbar;
mod updater;
mod wide;
mod wiki;
mod window_drag;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use aquilum_core::settings::models::AppConfig;
use masonry::app::{RenderRoot, RenderRootOptions, RenderRootSignal, WindowSizePolicy};
use masonry::core::keyboard::{Code, Key, KeyState, Location, Modifiers, NamedKey};
use masonry::core::{KeyboardEvent, PointerButton, PointerButtonEvent, PointerEvent, PointerInfo, PointerState, TextEvent};
use masonry::dpi::{PhysicalPosition, PhysicalSize};
use masonry::kurbo::Size;

use super::{App, Outcome, Popup};
use crate::ui::settings::schema::Section;
use crate::ui::theme;
use crate::workspace::Workspace;
use crate::test_dir::{MOUSE, TOUCH, moved, pointer_at, primary};
use support::*;

const W: u32 = 1000;
const H: u32 = 600;

fn bench_size() -> Option<(u32, u32)> {
    let size = std::env::var("AQUILUM_BENCH_SIZE").ok()?;
    let (w, h) = size.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

struct Harness {
    app: App,
    root: RenderRoot,
    signals: Rc<RefCell<Vec<RenderRootSignal>>>,
    vault: tempfile::TempDir,
    copied: Option<String>,
    _data: tempfile::TempDir,
    _theme: std::sync::MutexGuard<'static, ()>,
}
