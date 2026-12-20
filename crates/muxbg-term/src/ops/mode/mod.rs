use vte::Params;

use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn set_modes(&mut self, params: &Params, private: bool, on: bool) {
        let values: Vec<u16> = params
            .iter()
            .flat_map(|group| group.iter().copied())
            .collect();
        for value in values {
            if private {
                self.set_private_mode(value, on);
            } else {
                self.modes.set_ansi(value, on);
            }
        }
    }

    fn set_private_mode(&mut self, mode: u16, on: bool) {
        match mode {
            47 | 1047 | 1048 | 1049 => self.set_alt_mode(mode, on),
            _ => self.modes.set_private(mode, on),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, terminal};

    #[test]
    fn autowrap_toggles() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[?7l");
        assert!(!term.modes().autowrap);
        term.advance(b"\x1b[?7h");
        assert!(term.modes().autowrap);
    }

    #[test]
    fn bracketed_paste_toggles() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[?2004h");
        assert!(term.bracketed_paste());
        term.advance(b"\x1b[?2004l");
        assert!(!term.bracketed_paste());
    }

    #[test]
    fn cursor_visibility_toggles() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[?25l");
        assert!(!term.cursor_visible());
        term.advance(b"\x1b[?25h");
        assert!(term.cursor_visible());
    }

    #[test]
    fn application_cursor_toggles() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[?1h");
        assert!(term.application_cursor());
    }

    #[test]
    fn alternate_screen_preserves_primary() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "shell");
        term.advance(b"\x1b[?1049h\x1b[2Jvim");
        assert!(term.alternate_screen());
        assert_eq!(term.screen().row(0).cells[0].symbol, 'v');
        term.advance(b"\x1b[?1049l");
        assert!(!term.alternate_screen());
        assert_eq!(term.screen().row(0).cells[0].symbol, 's');
    }

    #[test]
    fn alternate_screen_restores_cursor() {
        let mut term = terminal(10, 3);
        term.advance(b"\x1b[2;3H\x1b[?1049h\x1b[3;3H\x1b[?1049l");
        assert_eq!(term.screen().cursor.row, 1);
        assert_eq!(term.screen().cursor.col, 2);
    }

    #[test]
    fn mode_47_switches_without_clearing_on_enter() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b[?47h");
        assert!(term.alternate_screen());
        term.advance(b"\x1b[?47l");
        assert!(!term.alternate_screen());
    }

    #[test]
    fn insert_mode_toggles() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b[4h");
        assert!(term.modes().insert);
        term.advance(b"\x1b[4l");
        assert!(!term.modes().insert);
    }
}
