use masonry::kurbo::{Circle, Point};

use super::super::super::super::markdown::{SECONDARY, TEXT};
use super::super::super::panel::Tone as Hue;
use super::super::super::tone::Tone;
use super::{Canvas, FONT, Label, width};
use crate::ui::tokens::size;

const DOT: f64 = 8.0;
const KEY: f64 = 12.0;
const KEY_LINE: f64 = 15.0;
const TITLE_LINE: f64 = 17.0;

#[derive(Default)]
pub(super) struct Head {
    title: Option<String>,
    legend: Vec<(Hue, String)>,
    card: bool,
}

impl Canvas {
    pub fn card(&mut self, title: Option<&str>, legend: Vec<(Hue, String)>) {
        self.head = Some(Head { title: title.map(str::to_owned), legend, card: true });
    }

    pub fn title(&mut self, title: Option<&str>, legend: Vec<(Hue, String)>) {
        self.head = Some(Head { title: title.map(str::to_owned), legend, card: false });
    }

    pub(super) fn heading(&mut self) {
        let Some(body) = self.bounds else { return };
        let head = self.head.take().unwrap_or_default();
        let pad = if head.card { size::GAP_3XL } else { size::GAP_2XL };
        let mut y = body.y0;
        if !head.legend.is_empty() {
            y -= size::GAP_2XL + KEY_LINE / 2.0;
            let mut x = body.x0;
            for (hue, name) in head.legend {
                self.shape(Circle::new((x + DOT / 2.0, y), DOT / 2.0), Some(Tone::Solid(hue)), None);
                x += DOT + size::GAP_MD;
                let w = width(&name, KEY);
                self.label(Label::new(Point::new(x, y), name, KEY, SECONDARY).medium().start(w));
                x += w + size::GAP_2XL;
            }
            y -= KEY_LINE / 2.0;
        }
        let inner = self.bounds.unwrap_or(body);
        if !head.card {
            y = inner.y0 - pad;
        }
        let left = if head.card { inner.x0 } else { inner.x0 - pad };
        if let Some(title) = head.title.filter(|t| !t.trim().is_empty()) {
            let w = width(&title, FONT);
            self.label(Label::new(Point::new(left, y - size::GAP_2XL - TITLE_LINE / 2.0), title, FONT, TEXT).bold().start(w));
        }
        let plate = if head.card { self.bounds.unwrap_or(inner) } else { inner };
        self.grow(plate.inflate(pad, pad));
    }
}
