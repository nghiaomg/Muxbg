use muxbg_proto::cell::Cell;
use muxbg_proto::geometry::Size;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub row: u16,
    pub col: u16,
    pub pending_wrap: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// Columns of text before the line wrapped into the next, 0 when it did not.
    pub wrap: u16,
    /// The row as it was before narrowing cut it, until something writes to it.
    uncut: Option<Vec<Cell>>,
}

impl Row {
    pub fn blank(cols: usize) -> Self {
        Self {
            cells: vec![Cell::blank(); cols],
            wrap: 0,
            uncut: None,
        }
    }

    pub fn resize(&mut self, cols: usize) {
        if cols < self.cells.len() && self.uncut.is_none() {
            self.uncut = Some(self.cells.clone());
        }
        if let Some(uncut) = &self.uncut {
            self.cells.clone_from(uncut);
            if cols >= self.cells.len() {
                self.uncut = None;
            }
        }
        // A wide character cannot be halved.
        let halves = self.cells.get(cols).is_some_and(Cell::is_continuation);
        self.cells.resize(cols, Cell::blank());
        if halves {
            if let Some(last) = self.cells.last_mut() {
                *last = Cell::blank();
            }
        }
    }

    pub fn erase(&mut self, range: std::ops::Range<usize>, cell: Cell) {
        let start = range.start.min(self.cells.len());
        let end = range.end.min(self.cells.len());
        if end == self.cells.len() {
            self.wrap = 0;
        }
        for slot in &mut self.cells[start..end] {
            *slot = cell.clone();
        }
    }

    pub fn insert_cells(&mut self, at: usize, count: usize, fill: Cell) {
        if at >= self.cells.len() || count == 0 {
            return;
        }
        self.wrap = 0;
        let len = self.cells.len();
        let count = count.min(len - at);
        for _ in 0..count {
            self.cells.insert(at, fill.clone());
        }
        self.cells.truncate(len);
    }

    pub fn delete_cells(&mut self, at: usize, count: usize, fill: Cell) {
        if at >= self.cells.len() || count == 0 {
            return;
        }
        let len = self.cells.len();
        let end = (at + count).min(len);
        self.wrap = 0;
        self.cells.drain(at..end);
        while self.cells.len() < len {
            self.cells.push(fill.clone());
        }
    }
}

#[derive(Clone, Debug)]
pub struct Grid {
    rows: Vec<Row>,
    pub cursor: Cursor,
    pub scroll_top: u16,
    pub scroll_bottom: u16,
}

impl Grid {
    pub fn new(size: Size) -> Self {
        let cols = size.cols.max(1) as usize;
        let rows = size.rows.max(1);
        Self {
            rows: (0..rows).map(|_| Row::blank(cols)).collect(),
            cursor: Cursor::default(),
            scroll_top: 0,
            scroll_bottom: rows - 1,
        }
    }

    pub fn width(&self) -> u16 {
        self.rows.first().map_or(0, |row| row.cells.len() as u16)
    }

    pub fn height(&self) -> u16 {
        self.rows.len() as u16
    }

    pub fn row(&self, index: u16) -> &Row {
        let index = index.min(self.height().saturating_sub(1)) as usize;
        &self.rows[index]
    }

    pub fn row_mut(&mut self, index: u16) -> &mut Row {
        let index = index.min(self.height().saturating_sub(1)) as usize;
        let row = &mut self.rows[index];
        row.uncut = None;
        row
    }

    pub fn cell(&self, row: u16, col: u16) -> &Cell {
        let col = col.min(self.width().saturating_sub(1)) as usize;
        &self.row(row).cells[col]
    }

    pub fn cell_mut(&mut self, row: u16, col: u16) -> &mut Cell {
        let col = col.min(self.width().saturating_sub(1)) as usize;
        &mut self.row_mut(row).cells[col]
    }

    /// Drops what narrowing cut off, for screens whose program redraws them.
    pub fn forget_cut_cells(&mut self) {
        for row in &mut self.rows {
            row.uncut = None;
        }
    }

    pub fn clear(&mut self) {
        let cols = self.width() as usize;
        for row in &mut self.rows {
            *row = Row::blank(cols);
        }
    }

    pub fn clear_row(&mut self, index: u16) {
        let cols = self.width() as usize;
        *self.row_mut(index) = Row::blank(cols);
    }

    pub fn resize(&mut self, size: Size) -> Vec<Row> {
        let cols = size.cols.max(1) as usize;
        let target_rows = size.rows.max(1) as usize;
        let mut removed = Vec::new();
        if target_rows < self.rows.len() {
            let remove_top = if self.cursor.row as usize >= target_rows {
                (self.cursor.row as usize + 1).saturating_sub(target_rows)
            } else {
                0
            };
            for _ in 0..remove_top.min(self.rows.len()) {
                removed.push(self.rows.remove(0));
                self.cursor.row = self.cursor.row.saturating_sub(1);
            }
            self.rows.truncate(target_rows);
        } else {
            while self.rows.len() < target_rows {
                self.rows.push(Row::blank(cols));
            }
        }
        for row in &mut self.rows {
            row.resize(cols);
        }
        self.cursor.row = self.cursor.row.min(self.height().saturating_sub(1));
        self.cursor.col = self.cursor.col.min(self.width().saturating_sub(1));
        self.cursor.pending_wrap = false;
        self.scroll_top = 0;
        self.scroll_bottom = self.height().saturating_sub(1);
        removed
    }

    pub fn scroll_up(&mut self, top: u16, bottom: u16, count: u16) -> Vec<Row> {
        let mut removed = Vec::new();
        if top > bottom || bottom >= self.height() {
            return removed;
        }
        let cols = self.width() as usize;
        for _ in 0..count {
            removed.push(self.rows.remove(top as usize));
            self.rows.insert(bottom as usize, Row::blank(cols));
        }
        removed
    }

    pub fn scroll_down(&mut self, top: u16, bottom: u16, count: u16) {
        if top > bottom || bottom >= self.height() {
            return;
        }
        let cols = self.width() as usize;
        for _ in 0..count {
            self.rows.remove(bottom as usize);
            self.rows.insert(top as usize, Row::blank(cols));
        }
    }

    pub fn insert_lines(&mut self, count: u16) {
        let top = self.cursor.row;
        let bottom = self.scroll_bottom;
        if top > bottom {
            return;
        }
        let cols = self.width() as usize;
        for _ in 0..count {
            self.rows.remove(bottom as usize);
            self.rows.insert(top as usize, Row::blank(cols));
        }
    }

    pub fn delete_lines(&mut self, count: u16) {
        let top = self.cursor.row;
        let bottom = self.scroll_bottom;
        if top > bottom {
            return;
        }
        let cols = self.width() as usize;
        for _ in 0..count {
            self.rows.remove(top as usize);
            self.rows.insert(bottom as usize, Row::blank(cols));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_grid_is_blank_and_sized() {
        let grid = Grid::new(Size::new(4, 2));
        assert_eq!(grid.width(), 4);
        assert_eq!(grid.height(), 2);
        assert!(grid.cell(1, 3).is_blank());
    }

    #[test]
    fn scroll_up_moves_rows_and_returns_removed() {
        let mut grid = Grid::new(Size::new(2, 3));
        grid.cell_mut(0, 0).symbol = 'a';
        grid.cell_mut(1, 0).symbol = 'b';
        grid.cell_mut(2, 0).symbol = 'c';
        let removed = grid.scroll_up(0, 2, 1);
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].cells[0].symbol, 'a');
        assert_eq!(grid.cell(0, 0).symbol, 'b');
        assert_eq!(grid.cell(1, 0).symbol, 'c');
        assert!(grid.cell(2, 0).is_blank());
    }

    #[test]
    fn scroll_down_inserts_blank_at_top() {
        let mut grid = Grid::new(Size::new(2, 2));
        grid.cell_mut(0, 0).symbol = 'a';
        grid.scroll_down(0, 1, 1);
        assert!(grid.cell(0, 0).is_blank());
        assert_eq!(grid.cell(1, 0).symbol, 'a');
    }

    #[test]
    fn resize_shrink_moves_cursor_rows_to_scrollback() {
        let mut grid = Grid::new(Size::new(3, 4));
        grid.cursor.row = 3;
        let removed = grid.resize(Size::new(3, 2));
        assert_eq!(removed.len(), 2);
        assert_eq!(grid.height(), 2);
        assert_eq!(grid.cursor.row, 1);
    }

    #[test]
    fn resize_grow_pads_rows() {
        let mut grid = Grid::new(Size::new(2, 2));
        grid.resize(Size::new(4, 3));
        assert_eq!(grid.width(), 4);
        assert_eq!(grid.height(), 3);
        assert_eq!(grid.row(2).cells.len(), 4);
    }

    #[test]
    fn insert_and_delete_lines() {
        let mut grid = Grid::new(Size::new(2, 3));
        grid.cell_mut(0, 0).symbol = 'a';
        grid.cell_mut(1, 0).symbol = 'b';
        grid.cursor.row = 0;
        grid.insert_lines(1);
        assert!(grid.cell(0, 0).is_blank());
        assert_eq!(grid.cell(1, 0).symbol, 'a');
        grid.delete_lines(1);
        assert_eq!(grid.cell(0, 0).symbol, 'a');
    }

    #[test]
    fn widening_brings_back_cut_cells() {
        let mut row = Row::blank(4);
        row.cells[3].symbol = 'd';
        row.resize(2);
        row.resize(3);
        row.resize(6);
        assert_eq!(row.cells[3].symbol, 'd');
        assert_eq!(row.cells.len(), 6);
    }

    #[test]
    fn writing_to_a_narrowed_row_drops_cut_cells() {
        let mut grid = Grid::new(Size::new(4, 1));
        grid.cell_mut(0, 3).symbol = 'd';
        grid.resize(Size::new(2, 1));
        grid.cell_mut(0, 0).symbol = 'x';
        grid.resize(Size::new(4, 1));
        assert!(grid.cell(0, 3).is_blank());
    }

    #[test]
    fn row_insert_cells_shifts_right() {
        let mut row = Row::blank(3);
        row.cells[0].symbol = 'a';
        row.cells[1].symbol = 'b';
        row.cells[2].symbol = 'c';
        row.insert_cells(1, 1, Cell::blank());
        assert_eq!(row.cells[0].symbol, 'a');
        assert!(row.cells[1].is_blank());
        assert_eq!(row.cells[2].symbol, 'b');
    }

    #[test]
    fn row_delete_cells_shifts_left() {
        let mut row = Row::blank(3);
        row.cells[0].symbol = 'a';
        row.cells[1].symbol = 'b';
        row.cells[2].symbol = 'c';
        row.delete_cells(0, 1, Cell::blank());
        assert_eq!(row.cells[0].symbol, 'b');
        assert_eq!(row.cells[1].symbol, 'c');
        assert!(row.cells[2].is_blank());
    }

    #[test]
    fn resize_breaks_trailing_wide_char() {
        let mut row = Row::blank(2);
        row.cells[0] = Cell::new(
            'あ',
            Default::default(),
            Default::default(),
            Default::default(),
        );
        row.cells[1] = Cell::continuation(Default::default());
        row.resize(1);
        assert!(row.cells[0].is_blank());
    }
}
