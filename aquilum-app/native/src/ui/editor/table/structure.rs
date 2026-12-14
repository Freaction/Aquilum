use super::model::{DEFAULT_COL, DEFAULT_ROW, Range2, Table};

fn shrink(start: usize, end: usize, index: usize) -> Option<(usize, usize)> {
    if index < start {
        Some((start - 1, end - 1))
    } else if index > end {
        Some((start, end))
    } else if start == end {
        None
    } else {
        Some((start, end - 1))
    }
}

fn grow(start: usize, end: usize, at: usize, from: usize) -> (usize, usize) {
    if at <= start {
        (start + 1, end + 1)
    } else if (start..=end).contains(&from) {
        (start, end + 1)
    } else {
        (start, end)
    }
}

impl Table {
    pub fn add_row(&mut self) {
        self.insert_row(self.rows(), self.rows());
    }

    pub fn add_col(&mut self) {
        self.insert_col(self.cols(), self.cols());
    }

    pub fn insert_row(&mut self, at: usize, from: usize) {
        let cols = self.cols();
        self.reshape(
            |table| {
                table.cells.insert(at, vec![String::new(); cols]);
                table.heights.insert(at, DEFAULT_ROW);
            },
            |m| {
                let (top, bottom) = grow(m.top, m.bottom, at, from);
                Some(Range2 { top, bottom, ..m })
            },
        );
    }

    pub fn insert_col(&mut self, at: usize, from: usize) {
        self.reshape(
            |table| {
                for row in &mut table.cells {
                    row.insert(at, String::new());
                }
                table.aligns.insert(at, None);
                table.widths.insert(at, DEFAULT_COL);
            },
            |m| {
                let (left, right) = grow(m.left, m.right, at, from);
                Some(Range2 { left, right, ..m })
            },
        );
    }

    pub fn delete_row(&mut self, index: usize) -> bool {
        if index >= self.rows() || self.rows() <= 2 {
            return false;
        }
        self.reshape(
            |table| {
                table.cells.remove(index);
                table.heights.remove(index);
            },
            |m| shrink(m.top, m.bottom, index).map(|(top, bottom)| Range2 { top, bottom, ..m }),
        );
        true
    }

    pub fn delete_col(&mut self, index: usize) -> bool {
        if index >= self.cols() || self.cols() <= 1 {
            return false;
        }
        self.reshape(
            |table| {
                for row in &mut table.cells {
                    row.remove(index);
                }
                table.aligns.remove(index);
                table.widths.remove(index);
            },
            |m| shrink(m.left, m.right, index).map(|(left, right)| Range2 { left, right, ..m }),
        );
        true
    }

    fn reshape(&mut self, change: impl FnOnce(&mut Self), moved: impl Fn(Range2) -> Option<Range2>) {
        let values: Vec<(Range2, String)> = self.merges.iter().map(|m| (*m, self.cells[m.top][m.left].clone())).collect();
        change(self);
        let mut merges = Vec::new();
        for (m, v) in values {
            let Some(r) = moved(m).filter(|r| !r.single()) else { continue };
            self.cells[r.top][r.left] = v;
            merges.push(r);
        }
        self.merges = merges;
        self.sync();
    }

    fn order(len: usize, start: usize, end: usize, dest: usize) -> Option<(Vec<usize>, Vec<usize>)> {
        let size = end - start + 1;
        let dest = dest.min(len - size);
        if dest == start {
            return None;
        }
        let mut order: Vec<usize> = (0..len).collect();
        let block: Vec<usize> = order.drain(start..=end).collect();
        order.splice(dest..dest, block);
        let mut back = vec![0; len];
        for (new, old) in order.iter().enumerate() {
            back[*old] = new;
        }
        Some((order, back))
    }

    pub fn move_rows(&mut self, top: usize, bottom: usize, dest: usize) -> bool {
        let Some((order, back)) = Self::order(self.rows(), top, bottom, dest) else { return false };
        self.cells = order.iter().map(|o| self.cells[*o].clone()).collect();
        self.heights = order.iter().map(|o| self.heights[*o]).collect();
        self.merges = self.merges.iter().map(|m| Range2 { top: back[m.top], bottom: back[m.bottom], ..*m }).collect();
        *self = self.clone().normalized();
        true
    }

    pub fn move_cols(&mut self, left: usize, right: usize, dest: usize) -> bool {
        let Some((order, back)) = Self::order(self.cols(), left, right, dest) else { return false };
        self.cells = self.cells.iter().map(|row| order.iter().map(|o| row[*o].clone()).collect()).collect();
        self.widths = order.iter().map(|o| self.widths[*o]).collect();
        self.aligns = order.iter().map(|o| self.aligns[*o]).collect();
        self.merges = self.merges.iter().map(|m| Range2 { left: back[m.left], right: back[m.right], ..*m }).collect();
        *self = self.clone().normalized();
        true
    }
}
