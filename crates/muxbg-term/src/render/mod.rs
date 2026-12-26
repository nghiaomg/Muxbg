use crate::grid::Row;
use crate::terminal::{CursorStyle, Terminal};

#[derive(Clone, Debug)]
pub struct View {
    pub lines: Vec<Row>,
    pub cursor: Option<(u16, u16)>,
    pub cursor_style: Option<CursorStyle>,
    pub scroll_offset: usize,
    pub max_scroll: usize,
    pub alt_screen: bool,
}

impl Terminal {
    pub fn view(&self) -> View {
        let rows = self.size.rows as usize;
        let cols = self.size.cols as usize;
        let scrollback_len = self.scrollback.len();
        let offset = self.scroll_offset();
        let start = scrollback_len - offset;
        let mut lines = Vec::with_capacity(rows);
        for index in start..start + rows {
            if index < scrollback_len {
                let mut row = self
                    .scrollback
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| Row::blank(cols));
                row.resize(cols);
                lines.push(row);
            } else {
                let grid_row = index - scrollback_len;
                if grid_row < rows {
                    lines.push(self.screen().row(grid_row as u16).clone());
                }
            }
        }
        let cursor = if offset == 0 && self.modes.cursor_visible {
            let cursor = self.screen().cursor;
            Some((cursor.row, cursor.col))
        } else {
            None
        };
        View {
            lines,
            cursor,
            cursor_style: self.cursor_style,
            scroll_offset: offset,
            max_scroll: scrollback_len,
            alt_screen: self.alt_active,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, line_text, terminal};

    #[test]
    fn view_tracks_written_text() {
        let mut term = terminal(10, 3);
        feed_line(&mut term, "hello");
        let view = term.view();
        assert_eq!(view.lines.len(), 3);
        assert_eq!(view.cursor, Some((0, 5)));
    }

    #[test]
    fn full_screen_view_never_shows_history() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "one\r\ntwo\r\nthree");
        term.scroll(1);
        term.advance(b"\x1b[?1049h\x1b[Happ");
        term.scroll(1);
        assert_eq!(term.view().scroll_offset, 0);
        assert_eq!(term.view().lines[0].cells[0].symbol, 'a');
    }

    #[test]
    fn view_hides_cursor_when_scrolled() {
        let mut term = terminal(5, 2);
        for index in 0..5 {
            feed_line(&mut term, &format!("line{index}\r\n"));
        }
        term.scroll(2);
        assert_eq!(term.view().cursor, None);
        assert_eq!(term.view().scroll_offset, 2);
    }

    #[test]
    fn scrolled_view_shows_history() {
        let mut term = terminal(5, 2);
        feed_line(&mut term, "a\r\nb\r\nc");
        term.scroll(1);
        let view = term.view();
        assert_eq!(view.lines[0].cells[0].symbol, 'a');
        assert_eq!(line_text(&term, 0), "b");
    }

    #[test]
    fn scroll_is_clamped() {
        let mut term = terminal(5, 2);
        term.scroll(-3);
        assert_eq!(term.scroll_offset(), 0);
        term.scroll(1000);
        assert_eq!(term.scroll_offset(), term.max_scroll());
    }
}
