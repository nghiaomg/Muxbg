use crate::terminal::{Event, Terminal};

impl Terminal {
    pub(crate) fn execute(&mut self, byte: u8) {
        match byte {
            0x07 => self.events.push(Event::Bell),
            0x08 => {
                let cursor = &mut self.screen_mut().cursor;
                cursor.col = cursor.col.saturating_sub(1);
                cursor.pending_wrap = false;
            }
            0x09 => self.tab(),
            0x0a..=0x0c => self.linefeed(),
            0x0d => {
                let cursor = &mut self.screen_mut().cursor;
                cursor.col = 0;
                cursor.pending_wrap = false;
            }
            0x0e => self.charset.use_g1 = true,
            0x0f => self.charset.use_g1 = false,
            _ => {}
        }
    }

    pub(crate) fn tab(&mut self) {
        let col = self.screen().cursor.col;
        let next = self.tabs.next(col).min(self.size.cols.saturating_sub(1));
        let cursor = &mut self.screen_mut().cursor;
        cursor.col = next;
        cursor.pending_wrap = false;
    }

    pub(crate) fn backtab(&mut self) {
        let col = self.screen().cursor.col;
        let previous = self.tabs.prev(col);
        let cursor = &mut self.screen_mut().cursor;
        cursor.col = previous;
        cursor.pending_wrap = false;
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::terminal;

    #[test]
    fn carriage_return_and_linefeed() {
        let mut term = terminal(10, 3);
        term.advance(b"hello\r\nworld");
        assert_eq!(term.screen().cursor.row, 1);
        assert_eq!(term.screen().cursor.col, 5);
    }

    #[test]
    fn backspace_moves_left() {
        let mut term = terminal(10, 2);
        term.advance(b"abc\x08x");
        assert_eq!(term.screen().cell(0, 2).symbol, 'x');
    }

    #[test]
    fn tab_moves_to_next_stop() {
        let mut term = terminal(20, 2);
        term.advance(b"\tx");
        assert_eq!(term.screen().cell(0, 8).symbol, 'x');
    }

    #[test]
    fn bell_is_reported() {
        let mut term = terminal(5, 2);
        term.advance(b"\x07");
        assert!(matches!(
            term.take_events().as_slice(),
            [crate::terminal::Event::Bell]
        ));
    }
}
