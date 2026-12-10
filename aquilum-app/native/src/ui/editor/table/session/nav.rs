use super::{Outcome, Session};
use crate::ui::editor::table::model::Range2;
use crate::ui::editor::table::view::TableView;

impl Session {
    pub fn select_all(&mut self, view: &TableView) {
        self.select(view, Range2 { top: 0, left: 0, bottom: view.model.rows() - 1, right: view.model.cols() - 1 });
    }

    pub fn next(&mut self, view: &TableView, back: bool) -> Outcome {
        let Some((r, c)) = self.active else { return Outcome::None };
        let model = &view.model;
        let anchors: Vec<(usize, usize)> = (0..model.rows()).flat_map(|r| (0..model.cols()).map(move |c| (r, c))).filter(|(r, c)| model.anchor(*r, *c) == (*r, *c)).collect();
        let i = anchors.iter().position(|a| *a == (r, c)).unwrap_or(0);
        if back {
            let (r, c) = anchors[i.saturating_sub(1)];
            self.activate(view, r, c, None);
            return Outcome::Repaint;
        }
        match anchors.get(i + 1) {
            Some(&(r, c)) => {
                self.activate(view, r, c, None);
                Outcome::Repaint
            }
            None => self.append_row(view, 0),
        }
    }

    pub fn down(&mut self, view: &TableView) -> Outcome {
        let Some((r, c)) = self.active else { return Outcome::None };
        let below = view.model.region(r, c).bottom + 1;
        if below < view.model.rows() {
            self.activate(view, below, c, None);
            return Outcome::Repaint;
        }
        self.append_row(view, c)
    }
}
