use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::Point;

use super::App;
use crate::interface::{Side, drawer_width};
use crate::system::DESKTOP;
use crate::ui::keymap::gesture::SASH_REACH;
use crate::ui::tokens::size;
use crate::ui::widgets::{Collapse, RAIL_WIDTH, SashAction};

const MIN: f64 = 180.0;
const PANEL_MIN: f64 = size::BUTTON_S_HEIGHT * 5.0 + size::SPACE_6 * 6.0;
const EDITOR_MIN: f64 = 300.0;

fn least(side: Side) -> f64 {
    if DESKTOP && side == Side::Panel { PANEL_MIN } else { MIN }
}

fn default(side: Side) -> f64 {
    match side {
        _ if !DESKTOP => MIN,
        Side::Sidebar => size::SIDEBAR_WIDTH + size::BORDER_1,
        Side::Panel => size::BACKLINKS_WIDTH,
    }
}

impl App {
    fn wanted(&self, side: Side) -> f64 {
        self.interface.width(side).unwrap_or(default(side)).max(least(side)).round()
    }

    fn spare(&self, sidebar: bool, panel: bool) -> f64 {
        if self.window.width <= 0.0 {
            return f64::INFINITY;
        }
        let rail = if self.interface.focus_mode() { 0.0 } else { RAIL_WIDTH };
        let taken = |side: Side, open: bool| if open { self.wanted(side) } else { 0.0 };
        self.room().width() - rail - EDITOR_MIN - taken(Side::Sidebar, sidebar) - taken(Side::Panel, panel)
    }

    pub(in crate::app) fn fitting(&self, sidebar: bool, panel: bool) -> (bool, bool) {
        let panel = panel && self.spare(sidebar, true) >= 0.0;
        (sidebar && self.spare(true, panel) >= 0.0, panel)
    }

    fn fit(&self, side: Side, width: f64) -> f64 {
        let (sidebar, panel) = self.visible_panels();
        width.min(self.spare(sidebar && side != Side::Sidebar, panel && side != Side::Panel)).max(least(side)).floor()
    }

    pub(in crate::app) fn panel_width(&self, side: Side) -> f64 {
        if self.compact() { drawer_width(self.room().width(), side) } else { self.fit(side, self.wanted(side)) }
    }

    fn set_panel_width(&self, root: &mut RenderRoot, side: Side, width: f64) {
        let Some(chrome) = &self.chrome else { return };
        let handle = if side == Side::Sidebar { &chrome.sidebar } else { &chrome.panel };
        handle.edit(root, |mut collapse| Collapse::set_width(&mut collapse, width));
    }

    pub(in crate::app) fn apply_widths(&self, root: &mut RenderRoot) {
        for side in [Side::Sidebar, Side::Panel] {
            self.set_panel_width(root, side, self.panel_width(side));
        }
    }

    pub fn sash_near(&self, root: &RenderRoot, at: Point, scale: f64) -> Option<Point> {
        let chrome = self.chrome.as_ref().filter(|_| !self.compact())?;
        let away = |x: f64| (x - at.x / scale).abs();
        let shown = [chrome.sidebar_sash, chrome.panel_parts.sash].into_iter().filter_map(|id| root.get_widget(id)).filter(|sash| !sash.ctx().is_stashed());
        let edge = shown.map(|sash| sash.ctx().bounding_box().center().x).filter(|&x| away(x) <= SASH_REACH).min_by(|&a, &b| away(a).total_cmp(&away(b)))?;
        Some(Point::new(edge * scale, at.y))
    }

    pub(in crate::app) fn on_sash(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> bool {
        let (Some(&sash), Some(chrome)) = (action.downcast_ref::<SashAction>(), &self.chrome) else { return false };
        let side = if id == chrome.sidebar_sash { Side::Sidebar } else if id == chrome.panel_parts.sash { Side::Panel } else { return false };
        if self.compact() {
            return true;
        }
        match sash {
            SashAction::Press => {
                let width = self.panel_width(side);
                self.resizing = Some((side, width, width));
            }
            SashAction::Drag(dx) => {
                let Some((_, start, _)) = self.resizing else { return true };
                let width = self.fit(side, start + if side == Side::Sidebar { dx } else { -dx });
                self.resizing = Some((side, start, width));
                self.set_panel_width(root, side, width);
            }
            SashAction::Release => {
                if let Some((_, start, width)) = self.resizing.take()
                    && width != start
                {
                    self.interface.set_width(side, Some(width));
                }
            }
            SashAction::Reset => {
                self.resizing = None;
                self.interface.set_width(side, None);
                self.apply_widths(root);
            }
        }
        true
    }
}
