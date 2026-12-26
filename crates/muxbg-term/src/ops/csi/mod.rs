use vte::Params;

use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn csi(&mut self, params: &Params, intermediates: &[u8], action: char) {
        // A marker or intermediate byte makes this a different command from the plain one.
        let known = match intermediates {
            [] => true,
            [b'?'] => matches!(action, 'h' | 'l' | 'n'),
            [b'>'] => action == 'c',
            [b' '] => action == 'q',
            [b'?', b'$'] => action == 'p',
            _ => false,
        };
        if !known {
            return;
        }
        let private = intermediates == b"?";
        let space = intermediates == b" ";
        let greater = intermediates == b">";
        let first = param(params, 0);
        let second = param(params, 1);
        match action {
            '@' => self.insert_chars(count(first)),
            'A' => self.move_up(count(first)),
            'B' => self.move_down(count(first)),
            'C' => self.move_forward(count(first)),
            'D' => self.move_back(count(first)),
            'E' => self.next_line(count(first)),
            'F' => self.prev_line(count(first)),
            'G' | '`' => self.horizontal_absolute(first),
            'H' | 'f' => self.position(first, second),
            'I' => {
                for _ in 0..count(first) {
                    self.tab();
                }
            }
            'J' => self.erase_display(first),
            'K' => self.erase_line(first),
            'L' => self.insert_lines(count(first)),
            'M' => self.delete_lines(count(first)),
            'P' => self.delete_chars(count(first)),
            'S' => self.scroll_region_up(count(first)),
            'T' => self.scroll_down_count(count(first)),
            'X' => self.erase_chars(count(first)),
            'Z' => {
                for _ in 0..count(first) {
                    self.backtab();
                }
            }
            'a' => self.move_forward(count(first)),
            'b' => self.repeat_last(count(first)),
            'c' => self.device_attributes(greater),
            'd' => self.vertical_absolute(first),
            'e' => self.move_down(count(first)),
            'g' => match first {
                0 => {
                    let col = self.screen().cursor.col;
                    self.tabs.clear(col);
                }
                3 => self.tabs.clear_all(),
                _ => {}
            },
            'h' => self.set_modes(params, private, true),
            'l' => self.set_modes(params, private, false),
            'm' => self.sgr(params),
            // DECRQM, answered only for synchronized updates, which programs probe.
            'p' if intermediates == b"?$" && first == 2026 => {
                let state = if self.modes.synchronized { 1 } else { 2 };
                self.respond(format!("\x1b[?2026;{state}$y").as_bytes());
            }
            'n' => self.device_status(first, private),
            'q' => {
                if space {
                    self.cursor_style =
                        (first != 0).then(|| crate::terminal::CursorStyle::from_decscusr(first));
                }
            }
            'r' => self.set_scroll_region(first, second),
            's' => self.save_cursor(),
            'u' => self.restore_cursor(),
            _ => {}
        }
    }

    pub(crate) fn set_scroll_region(&mut self, top: u16, bottom: u16) {
        let rows = self.size.rows;
        let top = top.saturating_sub(1).min(rows.saturating_sub(1));
        let bottom = if bottom == 0 {
            rows.saturating_sub(1)
        } else {
            bottom.saturating_sub(1).min(rows.saturating_sub(1))
        };
        if top < bottom {
            let screen = self.screen_mut();
            screen.scroll_top = top;
            screen.scroll_bottom = bottom;
            screen.cursor.row = 0;
            screen.cursor.col = 0;
            screen.cursor.pending_wrap = false;
            if self.modes.origin {
                self.position(1, 1);
            }
        }
    }
}

fn param(params: &Params, index: usize) -> u16 {
    params
        .iter()
        .nth(index)
        .and_then(|group| group.first().copied())
        .unwrap_or(0)
}

fn count(value: u16) -> u16 {
    if value == 0 {
        1
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, line_text, terminal};

    #[test]
    fn scroll_region_set_and_reset() {
        let mut term = terminal(5, 5);
        term.advance(b"\x1b[2;4r");
        assert_eq!(term.screen().scroll_top, 1);
        assert_eq!(term.screen().scroll_bottom, 3);
        term.advance(b"\x1b[r");
        assert_eq!(term.screen().scroll_top, 0);
        assert_eq!(term.screen().scroll_bottom, 4);
    }

    #[test]
    fn invalid_scroll_region_is_ignored() {
        let mut term = terminal(5, 5);
        term.advance(b"\x1b[4;2r");
        assert_eq!(term.screen().scroll_top, 0);
        assert_eq!(term.screen().scroll_bottom, 4);
    }

    #[test]
    fn repeat_last_char() {
        let mut term = terminal(10, 2);
        term.advance(b"x\x1b[3b");
        assert_eq!(line_text(&term, 0), "xxxx");
    }

    #[test]
    fn cursor_style_from_decscusr() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b[4 q");
        assert_eq!(
            term.cursor_style(),
            Some(crate::terminal::CursorStyle::Underline)
        );
        term.advance(b"\x1b[0 q");
        assert_eq!(term.cursor_style(), None);
    }

    #[test]
    fn tab_clear_and_backtab() {
        let mut term = terminal(20, 2);
        term.advance(b"\x1b[1;9H\x1b[0g\x1b[1;1H\t");
        assert_eq!(term.screen().cursor.col, 16);
        term.advance(b"\x1b[Z");
        assert_eq!(term.screen().cursor.col, 0);
    }

    #[test]
    fn synchronized_update_mode_is_tracked_and_reported() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b[?2026$p\x1b[?2026h\x1b[?2026$p");
        assert!(term.synchronized());
        let replies: Vec<_> = term.take_events();
        assert_eq!(
            replies,
            [
                crate::terminal::Event::Response(b"\x1b[?2026;2$y".to_vec()),
                crate::terminal::Event::Response(b"\x1b[?2026;1$y".to_vec()),
            ]
        );
        term.advance(b"\x1b[?2026l");
        assert!(!term.synchronized());
    }

    #[test]
    fn marked_sequences_do_not_run_the_plain_command() {
        let mut term = terminal(10, 3);
        feed_line(&mut term, "hello");
        term.advance(b"\x1b[s\x1b[3;4H");
        // Kitty keyboard push, pop and set, then XTSMGRAPHICS and a title mode.
        term.advance(b"\x1b[>1u\x1b[<u\x1b[=5u\x1b[?2;1;0S\x1b[>2T");
        assert_eq!(term.screen().cursor.row, 2);
        assert_eq!(term.screen().cursor.col, 3);
        assert_eq!(line_text(&term, 0), "hello");
    }

    #[test]
    fn erase_display_is_ignored_when_private() {
        let mut term = terminal(10, 2);
        feed_line(&mut term, "hello");
        term.advance(b"\x1b[?2J");
        assert_eq!(line_text(&term, 0), "hello");
    }
}
