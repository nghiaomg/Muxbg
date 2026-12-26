use muxbg_proto::cell::Cell;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn print(&mut self, c: char) {
        let c = self.charset.translate(c);
        let cols = self.size.cols;
        let Some(width) = UnicodeWidthChar::width(c) else {
            return;
        };
        let mut width = width as u16;
        if width == 0 {
            if is_ignorable_zero_width(c) {
                return;
            }
            self.combine(c);
            return;
        }
        if width > cols {
            width = cols;
        }
        if self.screen().cursor.pending_wrap {
            if self.modes.autowrap {
                self.wrap_line(cols);
            }
            self.screen_mut().cursor.pending_wrap = false;
        }
        if width == 2 && self.screen().cursor.col + 1 >= cols {
            if self.modes.autowrap {
                let used = self.screen().cursor.col;
                self.wrap_line(used);
            } else {
                self.screen_mut().cursor.col = cols.saturating_sub(1);
                width = 1;
            }
        }
        let (row, col) = {
            let cursor = self.screen().cursor;
            (cursor.row, cursor.col)
        };
        if self.modes.insert {
            let fill = self.pen.erase_cell();
            self.screen_mut()
                .row_mut(row)
                .insert_cells(col as usize, width as usize, fill);
        } else {
            if self.screen().cell(row, col).is_continuation() && col > 0 {
                self.screen_mut()
                    .row_mut(row)
                    .erase((col - 1) as usize..col as usize, Cell::blank());
            }
            self.clear_orphan(row, col + width);
        }
        if col + width >= cols {
            self.screen_mut().row_mut(row).wrap = 0;
        }
        let cell = self.pen.cell(c);
        let bg = self.pen.bg;
        {
            let screen = self.screen_mut();
            *screen.cell_mut(row, col) = cell;
            if width == 2 {
                *screen.cell_mut(row, col + 1) = Cell::continuation(bg);
            }
        }
        self.last_cell = Some((row, col));
        self.last_char = Some(c);
        let cursor = &mut self.screen_mut().cursor;
        cursor.col += width;
        if cursor.col >= cols {
            cursor.col = cols - 1;
            cursor.pending_wrap = true;
        }
    }

    /// Carries the text on to the next line, noting that the two belong together.
    fn wrap_line(&mut self, used: u16) {
        let row = self.screen().cursor.row;
        self.screen_mut().row_mut(row).wrap = used;
        self.linefeed();
        self.screen_mut().cursor.col = 0;
    }

    fn combine(&mut self, c: char) {
        let Some((row, col)) = self.last_cell else {
            return;
        };
        let target = if self.screen().cell(row, col).is_continuation() {
            col.saturating_sub(1)
        } else {
            col
        };
        self.screen_mut().cell_mut(row, target).push_combining(c);
        // VS16 asks for emoji presentation, which takes two columns.
        if c == '\u{fe0f}' {
            self.widen(row, target);
        }
    }

    fn widen(&mut self, row: u16, col: u16) {
        let cursor = self.screen().cursor;
        // Only the character just printed, with room left beside it, can grow.
        if cursor.row != row || cursor.col != col + 1 || cursor.pending_wrap {
            return;
        }
        let cell = self.screen().cell(row, col);
        if UnicodeWidthStr::width(cell.text().as_str()) != 2 {
            return;
        }
        let bg = cell.bg;
        if self.modes.insert {
            let fill = self.pen.erase_cell();
            self.screen_mut()
                .row_mut(row)
                .insert_cells(col as usize + 1, 1, fill);
        } else {
            self.clear_orphan(row, col + 2);
        }
        *self.screen_mut().cell_mut(row, col + 1) = Cell::continuation(bg);
        let cols = self.size.cols;
        let cursor = &mut self.screen_mut().cursor;
        cursor.col += 1;
        if cursor.col >= cols {
            cursor.col = cols - 1;
            cursor.pending_wrap = true;
        }
    }

    /// Blanks the second half of a wide character whose first half is being replaced.
    fn clear_orphan(&mut self, row: u16, col: u16) {
        if col < self.size.cols && self.screen().cell(row, col).is_continuation() {
            *self.screen_mut().cell_mut(row, col) = Cell::blank();
        }
    }

    pub(crate) fn repeat_last(&mut self, count: u16) {
        if let Some(c) = self.last_char {
            for _ in 0..count {
                self.print(c);
            }
        }
    }
}

fn is_ignorable_zero_width(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2064}' | '\u{feff}'
    )
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, line_text, terminal};

    #[test]
    fn prints_ascii() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "hello");
        assert_eq!(line_text(&term, 0), "hello");
        assert_eq!(term.screen().cursor.col, 5);
    }

    #[test]
    fn wraps_at_last_column() {
        let mut term = terminal(3, 2);
        feed_line(&mut term, "abcd");
        assert_eq!(line_text(&term, 0), "abc");
        assert_eq!(line_text(&term, 1), "d");
    }

    #[test]
    fn autowrap_off_overwrites_last_cell() {
        let mut term = terminal(3, 2);
        term.advance(b"\x1b[?7l");
        feed_line(&mut term, "abcd");
        assert_eq!(line_text(&term, 0), "abd");
    }

    #[test]
    fn wide_char_takes_two_columns() {
        let mut term = terminal(6, 2);
        feed_line(&mut term, "あx");
        assert_eq!(term.screen().cell(0, 0).symbol, 'あ');
        assert!(term.screen().cell(0, 1).is_continuation());
        assert_eq!(term.screen().cell(0, 2).symbol, 'x');
    }

    #[test]
    fn wide_char_wraps_at_edge() {
        let mut term = terminal(3, 2);
        feed_line(&mut term, "abあ");
        assert_eq!(line_text(&term, 0), "ab");
        assert_eq!(term.screen().cell(1, 0).symbol, 'あ');
    }

    #[test]
    fn combining_mark_attaches_to_previous_cell() {
        let mut term = terminal(6, 2);
        feed_line(&mut term, "e\u{301}");
        assert_eq!(term.screen().cell(0, 0).text(), "e\u{301}");
        assert_eq!(term.screen().cursor.col, 1);
    }

    #[test]
    fn insert_mode_shifts_cells() {
        let mut term = terminal(6, 2);
        feed_line(&mut term, "abc");
        term.advance(b"\x1b[1G\x1b[4hX");
        assert_eq!(line_text(&term, 0), "Xabc");
    }

    #[test]
    fn zero_width_space_is_ignored() {
        let mut term = terminal(6, 2);
        feed_line(&mut term, "a\u{200b}b");
        assert_eq!(line_text(&term, 0), "ab");
    }

    #[test]
    fn overwriting_wide_char_clears_continuation() {
        let mut term = terminal(6, 2);
        feed_line(&mut term, "あ");
        term.advance(b"\x1b[1Gx");
        assert_eq!(term.screen().cell(0, 0).symbol, 'x');
        assert!(term.screen().cell(0, 1).is_blank());
    }

    #[test]
    fn emoji_presentation_takes_two_columns() {
        let mut term = terminal(8, 2);
        feed_line(&mut term, "\u{2764}\u{fe0f}ab");
        assert!(term.screen().cell(0, 1).is_continuation());
        assert_eq!(term.screen().cell(0, 2).symbol, 'a');
        assert_eq!(term.screen().cursor.col, 4);
    }

    #[test]
    fn overwriting_widened_emoji_clears_both_halves() {
        let mut term = terminal(8, 2);
        feed_line(&mut term, "\u{2764}\u{fe0f}");
        term.advance(b"\x1b[1Gx");
        assert_eq!(term.screen().cell(0, 0).symbol, 'x');
        assert!(term.screen().cell(0, 1).is_blank());
    }

    #[test]
    fn emoji_in_the_last_column_stays_narrow() {
        let mut term = terminal(3, 2);
        feed_line(&mut term, "ab\u{2764}\u{fe0f}");
        assert_eq!(term.screen().cell(0, 2).symbol, '\u{2764}');
        assert_eq!(term.screen().cursor.row, 0);
    }

    #[test]
    fn wide_char_over_another_leaves_no_half() {
        let mut term = terminal(6, 2);
        feed_line(&mut term, "a\u{3042}");
        term.advance("\x1b[1G\u{3044}".as_bytes());
        assert!(term.screen().cell(0, 2).is_blank());
    }

    #[test]
    fn overwriting_continuation_clears_main_cell() {
        let mut term = terminal(6, 2);
        feed_line(&mut term, "あ");
        term.advance(b"\x1b[1;2Hy");
        assert!(term.screen().cell(0, 0).is_blank());
        assert_eq!(term.screen().cell(0, 1).symbol, 'y');
    }
}
