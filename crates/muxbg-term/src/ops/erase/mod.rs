use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn erase_display(&mut self, mode: u16) {
        let (row, col) = {
            let cursor = self.screen().cursor;
            (cursor.row, cursor.col)
        };
        let cols = self.size.cols as usize;
        let rows = self.size.rows;
        let erase = self.pen.erase_cell();
        match mode {
            0 => {
                self.screen_mut()
                    .row_mut(row)
                    .erase(col as usize..cols, erase.clone());
                for index in (row + 1)..rows {
                    self.screen_mut()
                        .row_mut(index)
                        .erase(0..cols, erase.clone());
                }
            }
            1 => {
                for index in 0..row {
                    self.screen_mut()
                        .row_mut(index)
                        .erase(0..cols, erase.clone());
                }
                self.screen_mut()
                    .row_mut(row)
                    .erase(0..(col as usize + 1), erase.clone());
            }
            2 => {
                for index in 0..rows {
                    self.screen_mut()
                        .row_mut(index)
                        .erase(0..cols, erase.clone());
                }
            }
            3 => {
                self.scrollback.clear();
                self.scroll_offset = 0;
                for index in 0..rows {
                    self.screen_mut()
                        .row_mut(index)
                        .erase(0..cols, erase.clone());
                }
            }
            _ => {}
        }
    }

    pub(crate) fn erase_line(&mut self, mode: u16) {
        let (row, col) = {
            let cursor = self.screen().cursor;
            (cursor.row, cursor.col)
        };
        let cols = self.size.cols as usize;
        let erase = self.pen.erase_cell();
        match mode {
            0 => {
                self.screen_mut()
                    .row_mut(row)
                    .erase(col as usize..cols, erase);
            }
            1 => {
                self.screen_mut()
                    .row_mut(row)
                    .erase(0..(col as usize + 1), erase);
            }
            2 => {
                self.screen_mut().row_mut(row).erase(0..cols, erase);
            }
            _ => {}
        }
    }

    pub(crate) fn erase_chars(&mut self, count: u16) {
        let (row, col) = {
            let cursor = self.screen().cursor;
            (cursor.row, cursor.col)
        };
        let erase = self.pen.erase_cell();
        self.screen_mut()
            .row_mut(row)
            .erase(col as usize..(col + count) as usize, erase);
    }

    pub(crate) fn insert_chars(&mut self, count: u16) {
        let (row, col) = {
            let cursor = self.screen().cursor;
            (cursor.row, cursor.col)
        };
        let fill = self.pen.erase_cell();
        self.screen_mut()
            .row_mut(row)
            .insert_cells(col as usize, count as usize, fill);
    }

    pub(crate) fn delete_chars(&mut self, count: u16) {
        let (row, col) = {
            let cursor = self.screen().cursor;
            (cursor.row, cursor.col)
        };
        let fill = self.pen.erase_cell();
        self.screen_mut()
            .row_mut(row)
            .delete_cells(col as usize, count as usize, fill);
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, line_text, terminal};

    #[test]
    fn erase_line_to_end() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "abcdef");
        term.advance(b"\x1b[1;3H\x1b[K");
        assert_eq!(line_text(&term, 0), "ab");
    }

    #[test]
    fn erase_line_to_start() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "abcdef");
        term.advance(b"\x1b[1;3H\x1b[1K");
        assert_eq!(line_text(&term, 0), "   def");
    }

    #[test]
    fn erase_display_below() {
        let mut term = terminal(10, 3);
        feed_line(&mut term, "one\r\ntwo\r\nthree");
        term.advance(b"\x1b[2;2H\x1b[J");
        assert_eq!(line_text(&term, 0), "one");
        assert_eq!(line_text(&term, 1), "t");
        assert_eq!(line_text(&term, 2), "");
    }

    #[test]
    fn erase_display_above() {
        let mut term = terminal(10, 3);
        feed_line(&mut term, "one\r\ntwo\r\nthree");
        term.advance(b"\x1b[2;2H\x1b[1J");
        assert_eq!(line_text(&term, 0), "");
        assert_eq!(line_text(&term, 1), "  o");
        assert_eq!(line_text(&term, 2), "three");
    }

    #[test]
    fn erase_display_all() {
        let mut term = terminal(10, 3);
        feed_line(&mut term, "one\r\ntwo");
        term.advance(b"\x1b[2J");
        assert_eq!(line_text(&term, 0), "");
        assert_eq!(line_text(&term, 1), "");
    }

    #[test]
    fn insert_and_delete_chars() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "abcdef");
        term.advance(b"\x1b[1;3H\x1b[2@");
        assert_eq!(line_text(&term, 0), "ab  cdef");
        term.advance(b"\x1b[2P");
        assert_eq!(line_text(&term, 0), "abcdef");
    }

    #[test]
    fn erase_chars_replaces_with_blanks() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "abcdef");
        term.advance(b"\x1b[1;3H\x1b[2X");
        assert_eq!(line_text(&term, 0), "ab  ef");
    }

    #[test]
    fn erase_uses_current_background() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[44m\x1b[2J");
        assert_eq!(
            term.screen().cell(0, 0).bg,
            muxbg_proto::color::Color::Indexed(4)
        );
    }
}
