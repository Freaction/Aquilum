use super::model::Row;

pub const MAX_PINS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub index: usize,
    pub top: f64,
}

pub fn pins(rows: &[Row], line: f64, step: f64) -> Vec<Pin> {
    let mut found = Vec::new();
    if line <= 0.0 {
        return found;
    }
    for slot in 0..MAX_PINS {
        let at = slot as f64 * step;
        let under = ((line + at) / step) as usize;
        let Some(row) = rows.get(under) else { break };
        let top = under as f64 * step - line;
        let index = if row.depth > slot {
            rows[..under].iter().rposition(|r| r.depth <= slot).expect("у вложенной строки есть родитель")
        } else if row.depth == slot && row.folder && row.expanded && top < at {
            under
        } else {
            break;
        };
        let depth = rows[index].depth;
        let end = rows[index + 1..].iter().position(|r| r.depth <= depth).map_or(rows.len(), |next| index + 1 + next);
        found.push(Pin { index, top: at.min(end as f64 * step - line - step) });
    }
    found
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const STEP: f64 = 10.0;

    fn row(name: &str, depth: usize, folder: bool) -> Row {
        Row { path: PathBuf::from(name), name: name.into(), folder, depth, expanded: folder, color: None, icon: None, items: None, guides: Vec::new(), marks: Vec::new(), active: false, selected: false }
    }

    fn rows() -> Vec<Row> {
        vec![
            row("A", 0, true),
            row("a1", 1, false),
            row("F", 1, true),
            row("f1", 2, false),
            row("f2", 2, false),
            row("a2", 1, false),
            row("B", 0, true),
            row("b1", 1, false),
            row("b2", 1, false),
        ]
    }

    fn at(line: f64) -> Vec<usize> {
        pins(&rows(), line, STEP).iter().map(|pin| pin.index).collect()
    }

    fn tops(line: f64) -> Vec<f64> {
        pins(&rows(), line, STEP).iter().map(|pin| pin.top).collect()
    }

    #[test]
    fn parent_sticks_as_soon_as_its_row_starts_to_leave() {
        assert!(at(0.0).is_empty());
        assert_eq!(at(5.0), [0]);
        assert_eq!(at(10.0), [0]);
    }

    #[test]
    fn nested_folder_sticks_under_its_parent() {
        assert_eq!(at(15.0), [0, 2]);
        assert_eq!(at(35.0), [0, 2]);
        assert_eq!(at(40.0), [0]);
    }

    #[test]
    fn next_folder_replaces_the_previous_one() {
        assert_eq!(at(55.0), [0]);
        assert!(at(60.0).is_empty());
        assert_eq!(at(61.0), [6]);
    }

    #[test]
    fn the_end_of_a_folder_pushes_its_pin_up_instead_of_hiding_the_next_row() {
        assert_eq!(tops(20.0), [0.0, 10.0]);
        assert_eq!(tops(33.0), [0.0, 7.0], "вложенную папку выталкивает её последняя строка");
        assert_eq!(tops(45.0), [0.0]);
        assert_eq!(tops(53.0), [-3.0], "верхнюю папку выталкивает следующая папка");
        assert_eq!(tops(75.0), [0.0]);
        assert_eq!(tops(85.0), [-5.0], "папку в конце списка выталкивает его конец");
    }
}
