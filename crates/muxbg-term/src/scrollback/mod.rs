use std::collections::VecDeque;

use crate::grid::Row;

#[derive(Clone, Debug)]
pub struct Scrollback {
    lines: VecDeque<Row>,
    limit: usize,
}

impl Scrollback {
    pub fn new(limit: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            limit,
        }
    }

    pub fn push(&mut self, row: Row) {
        if self.limit == 0 {
            return;
        }
        if self.lines.len() >= self.limit {
            self.lines.pop_front();
        }
        self.lines.push_back(row);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Row> {
        self.lines.get(index)
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn resize(&mut self, cols: u16) {
        for row in &mut self.lines {
            row.resize(cols as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_limit() {
        let mut scrollback = Scrollback::new(2);
        for _ in 0..5 {
            scrollback.push(Row::blank(3));
        }
        assert_eq!(scrollback.len(), 2);
    }

    #[test]
    fn zero_limit_drops_everything() {
        let mut scrollback = Scrollback::new(0);
        scrollback.push(Row::blank(3));
        assert!(scrollback.is_empty());
    }

    #[test]
    fn resize_pads_rows() {
        let mut scrollback = Scrollback::new(10);
        scrollback.push(Row::blank(2));
        scrollback.resize(5);
        assert_eq!(scrollback.get(0).unwrap().cells.len(), 5);
    }
}
