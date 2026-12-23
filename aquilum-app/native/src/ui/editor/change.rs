use std::ops::Range;

pub fn shift(at: usize, range: &Range<usize>, inserted: &str) -> usize {
    if at < range.start || at == range.start && !range.is_empty() {
        at
    } else if at < range.end {
        range.start + inserted.floor_char_boundary(at - range.start)
    } else {
        at - range.len() + inserted.len()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
}

impl Change {
    pub fn map(&self, at: usize) -> usize {
        shift(at, &(self.at..self.at + self.removed.len()), &self.inserted)
    }

    pub fn map_range(&self, range: &Range<usize>) -> Range<usize> {
        let start = self.map(range.start);
        let typed_after = range.end == self.at && self.removed.is_empty();
        start..if range.is_empty() { start } else if typed_after { range.end } else { self.map(range.end) }
    }
}

pub fn map(at: usize, changes: &[Change]) -> usize {
    changes.iter().fold(at, |at, change| change.map(at))
}

pub fn map_range(range: Range<usize>, changes: &[Change]) -> Range<usize> {
    changes.iter().fold(range, |range, change| change.map_range(&range))
}

pub fn between(old: &crop::Rope, new: &crop::Rope) -> Vec<Change> {
    let lines = pieces(&old.to_string(), &new.to_string(), |c| c == '\n');
    let words = lines.into_iter().flat_map(|line| {
        let start = line.at;
        pieces(&line.removed, &line.inserted, char::is_whitespace).into_iter().map(move |word| Change { at: start + word.at, ..word })
    });
    words.map(|word| narrowed(word, usize::MAX)).collect()
}

fn pieces(old: &str, new: &str, ends: fn(char) -> bool) -> Vec<Change> {
    let (before, after): (Vec<&str>, Vec<&str>) = (old.split_inclusive(ends).collect(), new.split_inclusive(ends).collect());
    let (mut at, mut row, mut changes) = (0, 0, Vec::new());
    for hunk in aquilum_core::documents::merge::line_diff::line_diff(&before, &after).hunks {
        at += before[row..hunk.from].concat().len();
        let change = Change { at, removed: before[hunk.from..hunk.to].concat(), inserted: hunk.lines.concat() };
        at += change.inserted.len();
        row = hunk.to;
        changes.push(change);
    }
    changes
}

pub fn narrowed(Change { at, removed, inserted }: Change, most: usize) -> Change {
    let mut head = removed.bytes().zip(inserted.bytes()).take_while(|(a, b)| a == b).count().min(most);
    while !removed.is_char_boundary(head) {
        head -= 1;
    }
    let mut tail = removed[head..].bytes().rev().zip(inserted[head..].bytes().rev()).take_while(|(a, b)| a == b).count();
    while !removed.is_char_boundary(removed.len() - tail) {
        tail -= 1;
    }
    Change { at: at + head, removed: removed[head..removed.len() - tail].to_owned(), inserted: inserted[head..inserted.len() - tail].to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(at: usize, removed: &str, inserted: &str) -> Change {
        Change { at, removed: removed.into(), inserted: inserted.into() }
    }

    #[test]
    fn a_position_moves_with_the_text_around_it() {
        let insert = change(4, "", "xx");
        assert_eq!([3, 4, 5].map(|at| insert.map(at)), [3, 6, 7]);
        let delete = change(4, "abc", "");
        assert_eq!([4, 5, 7, 9].map(|at| delete.map(at)), [4, 4, 4, 6]);
        let replace = change(4, "11", "9");
        assert_eq!([4, 5, 6, 8].map(|at| replace.map(at)), [4, 5, 5, 7]);
    }

    #[test]
    fn a_range_keeps_text_typed_at_either_edge_outside() {
        let range = 4..7;
        assert_eq!(change(4, "", "xx").map_range(&range), 6..9);
        assert_eq!(change(7, "", "xx").map_range(&range), 4..7);
        assert_eq!(change(5, "", "xx").map_range(&range), 4..9);
        assert_eq!(change(2, "ab", "").map_range(&range), 2..5);
        assert_eq!(change(4, "abc", "z").map_range(&range), 4..5);
        assert_eq!(change(3, "abcde", "").map_range(&range), 3..3);
        assert_eq!(change(4, "", "xx").map_range(&(4..4)), 6..6);
        assert_eq!(change(9, "", "xx").map_range(&range), 4..7);
    }

    #[test]
    fn changes_apply_one_after_another() {
        let changes = [change(8, "", "!"), change(2, "ab", "")];
        assert_eq!([0, 3, 9].map(|at| map(at, &changes)), [0, 2, 8]);
    }

    fn follow(old: &str, new: &str) -> String {
        let at = old.find('|').unwrap();
        let old = old.replace('|', "");
        let changes = between(&crop::Rope::from(old.as_str()), &crop::Rope::from(new.replace('|', "").as_str()));
        let new = new.replace('|', "");
        let mut moved = map(at, &changes);
        while !new.is_char_boundary(moved) {
            moved -= 1;
        }
        format!("{}|{}", &new[..moved], &new[moved..])
    }

    #[test]
    fn a_place_follows_its_text_into_a_whole_new_version() {
        for (old, new) in [
            ("один| два", "один| два"),
            ("один| два", "Ноль один| два"),
            ("один| два", "один| два три"),
            ("один|", "один снаружи|"),
            ("абв|\nгде", "Абв|\nгде!"),
            ("сверху\nначало| Раз.\n\nконец", "Сверху.\nНачало| Раз.\n\nконец снаружи"),
            ("первая\n\nвторая| строка\n\nтретья", "Первая!\n\nвторая| строка\n\nтретья?"),
            ("а\nб|\nв", "а\n|в"),
            ("а\nб|\nв", "а\nx|\nв"),
            ("а\nб|б\nв", "а\nX|\nв"),
            ("аб|в", "ав|в"),
            ("|", "текст|"),
            ("текст|", "|"),
            ("а|", "а\n|"),
            ("а\n|", "а|"),
            ("строка|", "\n\nстрока|"),
            ("x\ny|\nz", "x\nz\ny|\nz"),
            ("один два| три", "Ноль один два| три!"),
            ("один| два три", "Ноль один| два три!"),
            ("один два| три", "один ДВА| три"),
            ("а б| в г", "а х б| в г у"),
            ("начало первая| фраза конец", "Начало первая| фраза конец."),
        ] {
            assert_eq!(follow(old, new), new, "{old:?}");
        }
    }
}
