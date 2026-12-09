use std::collections::{HashMap, HashSet};
use std::sync::{Arc, MutexGuard};

use super::Inner;

#[derive(Default)]
pub(super) struct Links {
    known: HashMap<String, bool>,
    pending: HashSet<String>,
    unresolved: Arc<HashSet<String>>,
    stamp: u64,
    epoch: u64,
}

impl Links {
    pub(super) fn unresolved(&self) -> (Arc<HashSet<String>>, u64) {
        (Arc::clone(&self.unresolved), self.stamp)
    }

    fn fresh(&self, targets: Vec<String>) -> Vec<String> {
        let fresh: HashSet<String> = targets.into_iter().filter(|t| !self.known.contains_key(t) && !self.pending.contains(t)).collect();
        fresh.into_iter().collect()
    }

    fn stale(&mut self) -> Vec<String> {
        self.epoch += 1;
        let stale: HashSet<String> = self.known.keys().chain(&self.pending).cloned().collect();
        stale.into_iter().collect()
    }

    fn ask(&mut self, targets: &[String]) -> u64 {
        self.pending.extend(targets.iter().cloned());
        self.epoch
    }

    fn answer(&mut self, epoch: u64, targets: Vec<String>, resolved: impl Fn(usize) -> bool) -> bool {
        if epoch != self.epoch {
            return false;
        }
        for (i, target) in targets.into_iter().enumerate() {
            self.pending.remove(&target);
            self.known.insert(target, resolved(i));
        }
        let unresolved: HashSet<String> = self.known.iter().filter(|(_, resolved)| !**resolved).map(|(target, _)| target.clone()).collect();
        if unresolved == *self.unresolved {
            return false;
        }
        self.unresolved = Arc::new(unresolved);
        self.stamp += 1;
        true
    }
}

fn lock(inner: &Inner) -> MutexGuard<'_, Links> {
    inner.links.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn resolve(inner: &Arc<Inner>, targets: Vec<String>) {
    let mut links = lock(inner);
    let fresh = links.fresh(targets);
    spawn(inner, &mut links, fresh);
}

pub(super) fn refresh(inner: &Arc<Inner>) {
    let mut links = lock(inner);
    let stale = links.stale();
    spawn(inner, &mut links, stale);
}

fn spawn(inner: &Arc<Inner>, links: &mut Links, targets: Vec<String>) {
    if targets.is_empty() {
        return;
    }
    let epoch = links.ask(&targets);
    let inner = Arc::clone(inner);
    super::QUERIES.push(move || {
        let found = inner.core.search.resolve_wiki_links(&inner.workspace(), &inner.source(), &targets);
        let resolved = |i: usize| found.as_ref().map_or(true, |found| !found.complete || found.paths.get(i).is_some_and(Option::is_some));
        if lock(&inner).answer(epoch, targets, resolved) {
            inner.touch(true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::Links;

    fn note(name: &str) -> Vec<String> {
        vec![name.to_owned()]
    }

    #[test]
    fn an_answer_started_before_the_vault_changed_never_overwrites_the_fresh_one() {
        for fresh_first in [true, false] {
            let mut links = Links::default();
            let old = links.ask(&note("Новая"));
            let again = links.stale();
            assert_eq!(again, note("Новая"), "ссылка, которую проверяли во время изменения базы, проверяется заново");
            let new = links.ask(&again);
            let mut answers = vec![(new, true), (old, false)];
            if !fresh_first {
                answers.reverse();
            }
            for (epoch, resolved) in answers {
                links.answer(epoch, note("Новая"), |_| resolved);
            }
            assert!(links.unresolved().0.is_empty(), "устаревший ответ пометил созданную заметку несуществующей, свежий первым: {fresh_first}");
            assert!(links.pending.is_empty());
        }
    }

    #[test]
    fn known_and_waiting_links_are_asked_again_once_and_unchanged_answers_do_not_repaint() {
        let mut links = Links::default();
        assert!(links.stale().is_empty());
        let first = links.ask(&note("А"));
        assert!(links.answer(first, note("А"), |_| false), "новая несуществующая ссылка меняет вид");
        let stamp = links.unresolved().1;
        assert!(links.fresh(vec!["А".into(), "Б".into(), "Б".into()]) == note("Б"), "известная ссылка не спрашивается, повтор схлопывается");
        links.ask(&note("Б"));
        assert!(links.fresh(note("Б")).is_empty(), "ссылка в очереди не спрашивается второй раз");
        let mut again = links.stale();
        again.sort();
        assert_eq!(again, vec!["А".to_owned(), "Б".to_owned()]);
        let epoch = links.ask(&again);
        assert!(!links.answer(epoch, again, |at| at != 0), "тот же набор несуществующих ссылок не перерисовывает");
        assert_eq!(links.unresolved().1, stamp);
        assert!(links.pending.is_empty());
    }
}
