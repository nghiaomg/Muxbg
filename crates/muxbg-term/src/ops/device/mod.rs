use crate::terminal::{Event, Terminal};

impl Terminal {
    pub(crate) fn respond(&mut self, bytes: &[u8]) {
        self.events.push(Event::Response(bytes.to_vec()));
    }

    pub(crate) fn device_status(&mut self, kind: u16, private: bool) {
        match kind {
            5 => self.respond(b"\x1b[0n"),
            6 => {
                let (row, col, top) = {
                    let screen = self.screen();
                    (screen.cursor.row, screen.cursor.col, screen.scroll_top)
                };
                let row = if self.modes.origin {
                    row.saturating_sub(top)
                } else {
                    row
                };
                let marker = if private { "?" } else { "" };
                let response = format!("\x1b[{marker}{};{}R", row + 1, col + 1);
                self.respond(response.as_bytes());
            }
            _ => {}
        }
    }

    pub(crate) fn device_attributes(&mut self, secondary: bool) {
        if secondary {
            self.respond(b"\x1b[>1;10;0c");
        } else {
            self.respond(b"\x1b[?1;2c");
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::terminal;
    use crate::terminal::Event;

    fn response(term: &mut crate::terminal::Terminal) -> Vec<u8> {
        match term.take_events().as_slice() {
            [Event::Response(bytes)] => bytes.clone(),
            other => panic!("unexpected events: {other:?}"),
        }
    }

    #[test]
    fn cursor_position_report() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[3;4H\x1b[6n");
        assert_eq!(response(&mut term), b"\x1b[3;4R");
    }

    #[test]
    fn private_cursor_position_report() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[2;2H\x1b[?6n");
        assert_eq!(response(&mut term), b"\x1b[?2;2R");
    }

    #[test]
    fn origin_mode_report_is_relative() {
        let mut term = terminal(10, 10);
        term.advance(b"\x1b[3;7r\x1b[?6h\x1b[2;2H\x1b[6n");
        assert_eq!(response(&mut term), b"\x1b[2;2R");
    }

    #[test]
    fn status_report() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[5n");
        assert_eq!(response(&mut term), b"\x1b[0n");
    }

    #[test]
    fn primary_device_attributes() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[c");
        assert_eq!(response(&mut term), b"\x1b[?1;2c");
    }

    #[test]
    fn secondary_device_attributes() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[>c");
        assert_eq!(response(&mut term), b"\x1b[>1;10;0c");
    }
}
