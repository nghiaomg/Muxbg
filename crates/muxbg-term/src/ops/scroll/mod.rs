use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn linefeed(&mut self) {
        let (row, bottom) = {
            let screen = self.screen();
            (screen.cursor.row, screen.scroll_bottom)
        };
        if row == bottom {
            self.scroll_region_up(1);
        } else if row + 1 < self.size.rows {
            self.screen_mut().cursor.row += 1;
        }
        self.screen_mut().cursor.pending_wrap = false;
    }

    pub(crate) fn reverse_index(&mut self) {
        let (row, top, bottom) = {
            let screen = self.screen();
            (screen.cursor.row, screen.scroll_top, screen.scroll_bottom)
        };
        if row == top {
            self.screen_mut().scroll_down(top, bottom, 1);
        } else if row > 0 {
            self.screen_mut().cursor.row -= 1;
        }
        self.screen_mut().cursor.pending_wrap = false;
    }

    pub(crate) fn scroll_region_up(&mut self, count: u16) {
        let (top, bottom) = {
            let screen = self.screen();
            (screen.scroll_top, screen.scroll_bottom)
        };
        let removed = self.screen_mut().scroll_up(top, bottom, count);
        if top == 0 && !self.alt_active {
            let removed_count = removed.len();
            for row in removed {
                self.scrollback.push(row);
            }
            if self.scroll_offset > 0 {
                self.scroll_offset =
                    (self.scroll_offset + removed_count).min(self.scrollback.len());
            }
        }
    }

    pub(crate) fn scroll_down_count(&mut self, count: u16) {
        let (top, bottom) = {
            let screen = self.screen();
            (screen.scroll_top, screen.scroll_bottom)
        };
        self.screen_mut().scroll_down(top, bottom, count);
    }

    pub(crate) fn insert_lines(&mut self, count: u16) {
        self.screen_mut().insert_lines(count);
    }

    pub(crate) fn delete_lines(&mut self, count: u16) {
        self.screen_mut().delete_lines(count);
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, line_text, terminal};

    #[test]
    fn scrolling_at_bottom_enters_history() {
        let mut term = terminal(5, 2);
        feed_line(&mut term, "one\r\ntwo\r\nthree");
        assert_eq!(term.max_scroll(), 1);
        assert_eq!(line_text(&term, 0), "two");
        assert_eq!(line_text(&term, 1), "three");
    }

    #[test]
    fn reverse_index_scrolls_region_down() {
        let mut term = terminal(5, 3);
        feed_line(&mut term, "one\r\ntwo\r\nthree");
        term.advance(b"\x1b[1;1H\x1bM");
        assert_eq!(line_text(&term, 0), "");
        assert_eq!(line_text(&term, 1), "one");
        assert_eq!(line_text(&term, 2), "two");
    }

    #[test]
    fn scroll_region_limits_scrolling() {
        let mut term = terminal(5, 5);
        feed_line(&mut term, "a\r\nb\r\nc\r\nd\r\ne");
        term.advance(b"\x1b[2;4r\x1b[4;1H\n");
        assert_eq!(line_text(&term, 0), "a");
        assert_eq!(line_text(&term, 1), "c");
        assert_eq!(line_text(&term, 2), "d");
        assert_eq!(line_text(&term, 3), "");
        assert_eq!(line_text(&term, 4), "e");
    }

    #[test]
    fn insert_lines_shifts_down() {
        let mut term = terminal(5, 3);
        feed_line(&mut term, "a\r\nb\r\nc");
        term.advance(b"\x1b[2;1H\x1b[L");
        assert_eq!(line_text(&term, 0), "a");
        assert_eq!(line_text(&term, 1), "");
        assert_eq!(line_text(&term, 2), "b");
    }

    #[test]
    fn delete_lines_shifts_up() {
        let mut term = terminal(5, 3);
        feed_line(&mut term, "a\r\nb\r\nc");
        term.advance(b"\x1b[2;1H\x1b[M");
        assert_eq!(line_text(&term, 0), "a");
        assert_eq!(line_text(&term, 1), "c");
        assert_eq!(line_text(&term, 2), "");
    }

    #[test]
    fn csi_scroll_up_adds_history() {
        let mut term = terminal(5, 3);
        feed_line(&mut term, "a\r\nb\r\nc");
        term.advance(b"\x1b[S");
        assert_eq!(term.max_scroll(), 1);
        assert_eq!(line_text(&term, 0), "b");
    }

    #[test]
    fn scrolled_view_stays_anchored_while_output_arrives() {
        let mut term = terminal(5, 2);
        feed_line(&mut term, "a\r\nb\r\nc");
        term.scroll(1);
        let before = term.view().lines[0].cells[0].symbol;
        feed_line(&mut term, "\r\nd");
        assert_eq!(term.view().lines[0].cells[0].symbol, before);
    }
}
