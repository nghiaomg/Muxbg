use muxbg_proto::cell::Cell;
use muxbg_proto::frame::CopyLine;

use crate::grid::Row;
use crate::terminal::Terminal;

/// Most cells handed out at once, which keeps the message well inside a frame.
const CELL_BUDGET: usize = 2_000_000;

impl Terminal {
    /// The history and screen as copy mode reads them, with the index of the first
    /// line on screen. A full-screen program has no history of its own.
    pub fn copy_lines(&self) -> (Vec<CopyLine>, usize) {
        let history = if self.alternate_screen() {
            0
        } else {
            self.scrollback.len()
        };
        let rows = (0..self.screen().height()).map(|row| self.screen().row(row));
        let mut lines = Vec::new();
        let mut cells = 0;
        // Newest first, so a long history loses its oldest lines.
        let older = (0..history)
            .rev()
            .filter_map(|index| self.scrollback.get(index));
        for row in rows.rev().chain(older) {
            let line = copy_line(row);
            cells += line.cells.len();
            if cells > CELL_BUDGET {
                break;
            }
            lines.push(line);
        }
        lines.reverse();
        let from_bottom = usize::from(self.screen().height()) + self.scroll_offset();
        let top = lines.len().saturating_sub(from_bottom);
        (lines, top)
    }
}

fn copy_line(row: &Row) -> CopyLine {
    let wrapped = row.wrap > 0;
    let mut cells = row.cells.clone();
    if wrapped {
        cells.truncate(row.wrap as usize);
    } else {
        let blank = Cell::blank();
        while cells.last() == Some(&blank) {
            cells.pop();
        }
    }
    CopyLine { cells, wrapped }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, terminal};
    use muxbg_proto::frame::CopyLine;

    fn text(line: &CopyLine) -> String {
        line.cells.iter().map(|cell| cell.text()).collect()
    }

    #[test]
    fn hands_out_history_and_screen() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "one\r\ntwo\r\nthree");
        let (lines, top) = term.copy_lines();
        let texts: Vec<_> = lines.iter().map(text).collect();
        assert_eq!(texts, ["one", "two", "three"]);
        assert_eq!(top, 1);
        term.scroll(1);
        assert_eq!(term.copy_lines().1, 0);
    }

    #[test]
    fn marks_wrapped_lines() {
        let mut term = terminal(4, 3);
        feed_line(&mut term, "ab cdef");
        let (lines, _) = term.copy_lines();
        assert_eq!((text(&lines[0]).as_str(), lines[0].wrapped), ("ab c", true));
        assert_eq!((text(&lines[1]).as_str(), lines[1].wrapped), ("def", false));
        term.advance(b"\x1b[1;1H\x1b[2K");
        assert!(!term.copy_lines().0[0].wrapped);
    }

    #[test]
    fn full_screen_program_has_no_history() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "one\r\ntwo\r\nthree");
        term.advance(b"\x1b[?1049h\x1b[Happ");
        let (lines, top) = term.copy_lines();
        assert_eq!((lines.len(), top), (2, 0));
        assert_eq!(text(&lines[0]), "app");
    }
}
