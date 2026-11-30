use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_4, SQRT_2};

use chrono::{Datelike, Local, NaiveDate};
use masonry::kurbo::{Affine, Line, Point, Rect, RoundedRect, Shape};
use mermaid_rs_renderer::{GanttStatus, Graph};

use super::super::super::markdown::{DIAGRAM_MUTED, ON_ACCENT, TEXT};
use super::super::panel::Tone as Hue;
use super::super::shade::Look;
use super::super::tone::{Tone, tint};
use super::canvas::{BODY, BOLD, CAPTION, Canvas, Label, Pen, SMALL, width};
use super::hue;
use crate::i18n::{t, t_with};
use crate::ui::tokens::size;

const ROW: f64 = 30.0;
const BAR: f64 = 20.0;
const HEAD: f64 = 16.0;
const SCALE: f64 = -17.5;
const TOP: f64 = -4.0;
const CHART: f64 = 424.0;
const TICK: f64 = 56.0;
const STEPS: [(f64, &str); 6] = [(1.0, "%d.%m"), (7.0, "%d.%m"), (14.0, "%d.%m"), (30.0, "%m.%Y"), (91.0, "%m.%Y"), (365.0, "%Y")];
const DAYS: f64 = 3.0;
const MARK: f64 = 6.0;
const PILL: f64 = 18.0;
const INSET: f64 = 10.0;
const RING: f64 = 2.0;

fn day(value: &str) -> Option<f64> {
    NaiveDate::parse_from_str(&value.trim().replace(['/', '.'], "-"), "%Y-%m-%d").ok().map(|d| f64::from(d.num_days_from_ce()))
}

fn date(day: f64, format: &str) -> String {
    NaiveDate::from_num_days_from_ce_opt(day.round() as i32).map_or_else(String::new, |d| d.format(format).to_string())
}

fn length(value: &str) -> Option<f64> {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    let scale = match value.chars().rev().find(|c| c.is_alphabetic()).map(|c| c.to_ascii_lowercase()) {
        Some('w') => 7.0,
        Some('h') => 1.0 / 24.0,
        Some('m') => 30.0,
        Some('y') => 365.0,
        _ => 1.0,
    };
    Some(digits.parse::<f64>().ok()? * scale)
}

pub(super) fn draw(graph: &Graph, canvas: &mut Canvas) {
    let tasks = &graph.gantt_tasks;
    if tasks.is_empty() {
        return;
    }
    let origin = tasks.iter().filter_map(|t| t.start.as_deref().and_then(day)).reduce(f64::min);
    let (mut ends, mut cursor) = (HashMap::new(), 0.0f64);
    let spans: Vec<(f64, f64)> = tasks
        .iter()
        .map(|t| {
            let long = t.duration.as_deref().and_then(length).unwrap_or(DAYS).max(0.1);
            let after = t.after.as_deref().and_then(|a| ends.get(a).copied());
            let start = t.start.as_deref().and_then(day).or(after).unwrap_or(origin.unwrap_or(0.0) + cursor);
            ends.insert(t.id.as_str(), start + long);
            cursor = cursor.max(start + long + 0.5);
            (start, long)
        })
        .collect();
    let first = spans.iter().map(|s| s.0).fold(f64::MAX, f64::min);
    let last = spans.iter().map(|s| s.0 + s.1).fold(f64::MIN, f64::max).max(first + 1.0);
    let scale = CHART / (last - first);
    let compact = graph.gantt_display_mode.as_deref().is_some_and(|m| m.eq_ignore_ascii_case("compact"));
    let milestone = |s: Option<GanttStatus>| s == Some(GanttStatus::Milestone);
    let (mut y, mut lanes, mut current, mut heads, mut rows) = (0.0, Vec::<(f64, f64)>::new(), None, Vec::new(), Vec::new());
    for (t, &(start, long)) in tasks.iter().zip(&spans) {
        if t.section.as_deref() != current {
            current = t.section.as_deref();
            lanes.clear();
            if let Some(name) = current {
                heads.push((name.to_uppercase(), y + HEAD - size::GAP_MD));
                y += HEAD;
            }
        }
        let mid = match lanes.iter_mut().find(|(_, end)| compact && start >= *end) {
            Some(lane) => {
                lane.1 = start + long;
                lane.0
            }
            None => {
                lanes.push((y + ROW / 2.0, start + long));
                y += ROW;
                y - ROW / 2.0
            }
        };
        let tint = match t.status {
            Some(GanttStatus::Crit | GanttStatus::Milestone) => Hue::Danger,
            _ => hue(heads.len().saturating_sub(1)),
        };
        rows.push((mid, tint));
    }
    let names = tasks.iter().filter(|t| !compact && !milestone(t.status)).map(|t| width(&t.label, SMALL) * BOLD);
    let left = names.chain(heads.iter().map(|(name, _)| width(name, CAPTION) * BOLD)).fold(0.0, f64::max) + size::GAP_XL;
    let (right, bottom) = (left + CHART, y + size::GAP_LG);
    let x = |t: f64| left + (t - first) * scale;
    let (step, format) = STEPS.into_iter().find(|s| s.0 * scale >= TICK).unwrap_or(STEPS[5]);
    let mut tick = first;
    while tick < last {
        canvas.shape(Line::new((x(tick), TOP), (x(tick), bottom)), None, Some(Pen::border(Tone::Grid)));
        let text = if origin.is_some() { date(tick, format) } else { format!("{:.0}", tick - first) };
        if right - x(tick) >= width(&text, SMALL) * BOLD + size::GAP_MD * 2.0 {
            canvas.label(Label::new(Point::new(x(tick) + size::GAP_MD, SCALE), text, SMALL, DIAGRAM_MUTED).medium().start(0.0));
        }
        tick += step;
    }
    canvas.shape(Line::new((right, TOP), (right, bottom)), None, Some(Pen::border(Tone::Grid)));
    for (k, (name, at)) in heads.iter().enumerate() {
        canvas.label(Label::new(Point::new(0.0, *at), name.as_str(), CAPTION, tint(hue(k))).bold().start(0.0));
    }
    let now = f64::from(Local::now().date_naive().num_days_from_ce());
    let mut solid = Vec::new();
    for ((t, &(start, long)), &(mid, tint)) in tasks.iter().zip(&spans).zip(&rows) {
        let x0 = x(start);
        if milestone(t.status) {
            let reach = MARK * SQRT_2 * 2.0;
            solid.push(Rect::from_center_size((x0, mid), (reach, reach)));
            let mut mark = RoundedRect::new(-MARK, -MARK, MARK, MARK, size::RADIUS_MD).to_path(0.1);
            mark.apply_affine(Affine::translate((x0, mid)) * Affine::rotate(FRAC_PI_4));
            canvas.shape(mark, Some(Tone::Role(tint, Look::Flat)), None);
            canvas.label(Label::new(Point::new(x0 + MARK * SQRT_2 + size::GAP_MD, mid), t.label.as_str(), BODY, TEXT).bold().start(0.0).backed());
            continue;
        }
        let bar = Rect::new(x0, mid - BAR / 2.0, x(start + long).max(x0 + BAR), mid + BAR / 2.0);
        solid.push(bar);
        let (look, pen) = match t.status {
            Some(GanttStatus::Active) => (Look::Head, Some(Pen::new(Tone::Editor, RING))),
            _ => (Look::Solid, None),
        };
        canvas.shape(RoundedRect::from_rect(bar, BAR / 2.0), Some(Tone::Role(tint, look)), pen);
        let done = match t.status {
            Some(GanttStatus::Done) => Some(1.0),
            _ => origin.map(|_| ((now - start) / long).clamp(0.0, 1.0)),
        };
        let share = done.map(|d| t_with("diagram.percent", &[("n", &format!("{:.0}", d * 100.0))]));
        if let Some(share) = share.filter(|s| bar.width() >= width(s, CAPTION) * BOLD + INSET * 2.0) {
            canvas.label(Label::new(Point::new(bar.x0 + INSET, mid), share, CAPTION, ON_ACCENT).bold().start(0.0));
        }
        let at = if compact { bar.x1 + size::GAP_LG } else { 0.0 };
        canvas.label(Label::new(Point::new(at, mid), t.label.as_str(), SMALL, TEXT).medium().start(0.0).backed());
    }
    if origin.is_some() && (first..=last).contains(&now) {
        let (at, text) = (x(now), t("history.today"));
        let pen = Pen::new(Tone::Role(Hue::Accent, Look::Flat), RING).dashed();
        let mut cuts: Vec<(f64, f64)> = solid.iter().map(|r| r.inflate(size::GAP_SM, size::GAP_SM)).filter(|r| (r.x0..=r.x1).contains(&at)).map(|r| (r.y0, r.y1)).collect();
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut from = TOP;
        for (y0, y1) in cuts.into_iter().chain([(bottom, bottom)]) {
            if y0 > from {
                canvas.shape(Line::new((at, from), (at, y0.min(bottom))), None, Some(pen));
            }
            from = from.max(y1);
        }
        let pill = Rect::from_center_size((at, bottom + size::GAP_XS + PILL / 2.0), (width(&text, CAPTION) * BOLD + size::GAP_2XL, PILL));
        canvas.shape(RoundedRect::from_rect(pill, PILL / 2.0), Some(Tone::Role(Hue::Accent, Look::Flat)), None);
        canvas.label(Label::new(pill.center(), text, CAPTION, ON_ACCENT).bold());
    }
    canvas.title(graph.gantt_title.as_deref(), Vec::new());
}
