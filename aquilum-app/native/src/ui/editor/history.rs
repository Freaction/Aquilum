use std::time::{Duration, Instant};

use super::change::Change;

const GROUP: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Typing,
    Deleting,
    Other,
    Block,
    Outside,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub changes: Vec<Change>,
    pub before: (usize, usize),
    pub after: (usize, usize),
    pub kind: Kind,
    pub time: Instant,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

fn merge(last: &mut Change, next: &Change, kind: Kind) -> bool {
    let merged = match kind {
        Kind::Typing => next.removed.is_empty() && !next.inserted.contains('\n') && last.at + last.inserted.len() == next.at,
        Kind::Deleting => next.at + next.removed.len() == last.at || next.at == last.at,
        Kind::Block => next.at == last.at && last.inserted == next.removed,
        Kind::Other | Kind::Outside => false,
    };
    if !merged {
        return false;
    }
    match kind {
        Kind::Typing => last.inserted.push_str(&next.inserted),
        Kind::Deleting if next.at < last.at => {
            last.removed.insert_str(0, &next.removed);
            last.at = next.at;
        }
        Kind::Deleting => last.removed.push_str(&next.removed),
        _ => last.inserted.clone_from(&next.inserted),
    }
    true
}

impl History {
    pub fn record(&mut self, step: Step) {
        self.redo.clear();
        if let Some(last) = self.undo.last_mut()
            && last.kind == step.kind
            && step.time.duration_since(last.time) < GROUP
            && let ([previous], [next]) = (last.changes.as_mut_slice(), step.changes.as_slice())
            && merge(previous, next, step.kind)
        {
            last.after = step.after;
            last.time = step.time;
            return;
        }
        self.undo.push(step);
    }

    pub fn has(&self, redo: bool) -> bool {
        let steps = if redo { &self.redo } else { &self.undo };
        !steps.is_empty()
    }

    pub fn take(&mut self, redo: bool) -> Option<Step> {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let step = from.pop()?;
        to.push(step.clone());
        Some(step)
    }

    pub fn rebase(&mut self, quiet: &Change, kind: Kind) -> bool {
        let text = |step: &Step| step.kind != Kind::Outside;
        if kind == Kind::Outside {
            self.undo.retain(text);
            self.redo.retain(text);
            return true;
        }
        let end = quiet.at + quiet.removed.len();
        let later = |step: &Step| !text(step) || step.changes.iter().all(|change| change.at >= end && change.at > quiet.at);
        if !self.undo.iter().chain(&self.redo).all(later) {
            return false;
        }
        for step in self.undo.iter_mut().chain(&mut self.redo).filter(|step| text(step)) {
            step.changes.iter_mut().for_each(|change| change.at = quiet.map(change.at));
            step.before = (quiet.map(step.before.0), quiet.map(step.before.1));
            step.after = (quiet.map(step.after.0), quiet.map(step.after.1));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(at: usize, kind: Kind) -> Step {
        Step { changes: vec![Change { at, removed: String::new(), inserted: "!".into() }], before: (at, at), after: (at + 1, at + 1), kind, time: Instant::now() }
    }

    fn quiet(at: usize, removed: &str, inserted: &str) -> Change {
        Change { at, removed: removed.into(), inserted: inserted.into() }
    }

    #[test]
    fn a_quiet_change_above_moves_the_steps_below_it() {
        let mut history = History::default();
        history.record(typed(20, Kind::Other));
        assert!(history.rebase(&quiet(5, "abc", "abcdef"), Kind::Other));
        let step = history.take(false).unwrap();
        assert_eq!((step.changes[0].at, step.before, step.after), (23, (23, 23), (24, 24)));
    }

    #[test]
    fn a_step_above_inside_or_at_a_quiet_change_is_not_moved() {
        for (at, removed) in [(7, ""), (3, "abcd"), (5, "")] {
            let mut history = History::default();
            history.record(typed(5, Kind::Other));
            assert!(!history.rebase(&quiet(at, removed, "zz"), Kind::Other), "правка в {at}");
        }
    }

    #[test]
    fn a_quiet_change_of_hidden_fields_drops_only_their_steps() {
        let mut history = History::default();
        history.record(typed(20, Kind::Other));
        history.record(typed(3, Kind::Outside));
        assert!(history.rebase(&quiet(3, "a", "b"), Kind::Outside));
        assert_eq!(history.take(false).unwrap().changes[0].at, 20, "шаг текста цел и не сдвинут");
        assert!(history.take(false).is_none());
    }
}
