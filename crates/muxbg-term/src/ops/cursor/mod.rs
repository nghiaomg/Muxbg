use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn move_up(&mut self, count: u16) {
        let (row, top, bottom) = {
            let screen = self.screen();
            (screen.cursor.row, screen.scroll_top, screen.scroll_bottom)
        };
        let floor = if row >= top && row <= bottom { top } else { 0 };
        let cursor = &mut self.screen_mut().cursor;
        cursor.row = row.saturating_sub(count).max(floor);
        cursor.pending_wrap = false;
    }

    pub(crate) fn move_down(&mut self, count: u16) {
        let (row, top, bottom, rows) = {
            let screen = self.screen();
            (
                screen.cursor.row,
                screen.scroll_top,
                screen.scroll_bottom,
                self.size.rows,
            )
        };
        let ceiling = if row >= top && row <= bottom {
            bottom
        } else {
            rows.saturating_sub(1)
        };
        let cursor = &mut self.screen_mut().cursor;
        cursor.row = row.saturating_add(count).min(ceiling);
        cursor.pending_wrap = false;
    }

    pub(crate) fn move_forward(&mut self, count: u16) {
        let cols = self.size.cols;
        let cursor = &mut self.screen_mut().cursor;
        cursor.col = cursor.col.saturating_add(count).min(cols.saturating_sub(1));
        cursor.pending_wrap = false;
    }

    pub(crate) fn move_back(&mut self, count: u16) {
        let cursor = &mut self.screen_mut().cursor;
        cursor.col = cursor.col.saturating_sub(count);
        cursor.pending_wrap = false;
    }

    pub(crate) fn next_line(&mut self, count: u16) {
        self.move_down(count);
        self.screen_mut().cursor.col = 0;
    }

    pub(crate) fn prev_line(&mut self, count: u16) {
        self.move_up(count);
        self.screen_mut().cursor.col = 0;
    }

    pub(crate) fn position(&mut self, row: u16, col: u16) {
        let (top, bottom) = {
            let screen = self.screen();
            (screen.scroll_top, screen.scroll_bottom)
        };
        let target_row = if self.modes.origin {
            top + row.saturating_sub(1).min(bottom - top)
        } else {
            row.saturating_sub(1).min(self.size.rows - 1)
        };
        let target_col = col.saturating_sub(1).min(self.size.cols - 1);
        let cursor = &mut self.screen_mut().cursor;
        cursor.row = target_row;
        cursor.col = target_col;
        cursor.pending_wrap = false;
    }

    pub(crate) fn horizontal_absolute(&mut self, col: u16) {
        let cols = self.size.cols;
        let cursor = &mut self.screen_mut().cursor;
        cursor.col = col.saturating_sub(1).min(cols - 1);
        cursor.pending_wrap = false;
    }

    pub(crate) fn vertical_absolute(&mut self, row: u16) {
        let col = self.screen().cursor.col;
        self.position(row, col + 1);
    }

    pub(crate) fn save_cursor(&mut self) {
        let index = self.alt_active as usize;
        self.saved[index] = self.snapshot_cursor();
    }

    pub(crate) fn restore_cursor(&mut self) {
        let index = self.alt_active as usize;
        let saved = self.saved[index];
        self.apply_snapshot(saved);
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::terminal;

    #[test]
    fn position_is_one_based() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[3;4H");
        assert_eq!(term.screen().cursor.row, 2);
        assert_eq!(term.screen().cursor.col, 3);
    }

    #[test]
    fn position_clamps_to_screen() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[99;99H");
        assert_eq!(term.screen().cursor.row, 4);
        assert_eq!(term.screen().cursor.col, 9);
    }

    #[test]
    fn cursor_moves_are_bounded() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[10A\x1b[10D");
        assert_eq!(term.screen().cursor.row, 0);
        assert_eq!(term.screen().cursor.col, 0);
        term.advance(b"\x1b[10B\x1b[10C");
        assert_eq!(term.screen().cursor.row, 4);
        assert_eq!(term.screen().cursor.col, 9);
    }

    #[test]
    fn origin_mode_addresses_scroll_region() {
        let mut term = terminal(10, 10);
        term.advance(b"\x1b[3;7r\x1b[?6h\x1b[1;1H");
        assert_eq!(term.screen().cursor.row, 2);
        term.advance(b"\x1b[99;1H");
        assert_eq!(term.screen().cursor.row, 6);
    }

    #[test]
    fn save_and_restore_cursor() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[2;3H\x1b7\x1b[5;5H\x1b8");
        assert_eq!(term.screen().cursor.row, 1);
        assert_eq!(term.screen().cursor.col, 2);
    }

    #[test]
    fn csi_save_restore_cursor() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[2;3H\x1b[s\x1b[5;5H\x1b[u");
        assert_eq!(term.screen().cursor.row, 1);
        assert_eq!(term.screen().cursor.col, 2);
    }

    #[test]
    fn horizontal_absolute_moves_within_bounds() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[50G");
        assert_eq!(term.screen().cursor.col, 9);
    }
}
