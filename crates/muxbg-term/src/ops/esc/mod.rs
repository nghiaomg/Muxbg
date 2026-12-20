use muxbg_proto::cell::Cell;
use muxbg_proto::color::{Attrs, Color};

use crate::charset::Charset;
use crate::grid::Cursor;
use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn esc(&mut self, intermediates: &[u8], byte: u8) {
        match intermediates.first() {
            Some(b'(') => self.charset.designate(b'(', charset_from(byte)),
            Some(b')') => self.charset.designate(b')', charset_from(byte)),
            Some(b'#') => {
                if byte == b'8' {
                    self.alignment_test();
                }
            }
            Some(_) => {}
            None => match byte {
                b'7' => self.save_cursor(),
                b'8' => self.restore_cursor(),
                b'D' => self.linefeed(),
                b'E' => {
                    self.screen_mut().cursor.col = 0;
                    self.linefeed();
                }
                b'H' => {
                    let col = self.screen().cursor.col;
                    self.tabs.set(col);
                }
                b'M' => self.reverse_index(),
                b'c' => self.reset(),
                b'=' => self.modes.keypad = true,
                b'>' => self.modes.keypad = false,
                _ => {}
            },
        }
    }

    fn alignment_test(&mut self) {
        let (rows, cols) = (self.size.rows, self.size.cols);
        for row in 0..rows {
            for col in 0..cols {
                *self.screen_mut().cell_mut(row, col) =
                    Cell::new('E', Color::Default, Color::Default, Attrs::default());
            }
        }
        let screen = self.screen_mut();
        screen.scroll_top = 0;
        screen.scroll_bottom = rows - 1;
        screen.cursor = Cursor::default();
    }
}

fn charset_from(byte: u8) -> Charset {
    match byte {
        b'0' => Charset::DecSpecial,
        _ => Charset::Ascii,
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::{feed_line, line_text, terminal};

    #[test]
    fn dec_special_graphics_renders_box_drawing() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b(0lqqqk\x1b(B");
        assert_eq!(line_text(&term, 0), "┌───┐");
    }

    #[test]
    fn shift_out_uses_g1() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b)0\x0eq\x0f");
        assert_eq!(line_text(&term, 0), "─");
    }

    #[test]
    fn save_restore_via_esc_7_8() {
        let mut term = terminal(10, 5);
        term.advance(b"\x1b[3;3H\x1b7\x1b[1;1H\x1b8");
        assert_eq!(term.screen().cursor.row, 2);
        assert_eq!(term.screen().cursor.col, 2);
    }

    #[test]
    fn alignment_test_fills_screen() {
        let mut term = terminal(4, 3);
        term.advance(b"\x1b#8");
        assert_eq!(line_text(&term, 0), "EEEE");
        assert_eq!(line_text(&term, 2), "EEEE");
    }

    #[test]
    fn full_reset_clears_screen_and_modes() {
        let mut term = terminal(10, 3);
        feed_line(&mut term, "hello");
        term.advance(b"\x1b[?1h\x1bc");
        assert_eq!(line_text(&term, 0), "");
        assert!(!term.application_cursor());
    }

    #[test]
    fn set_tab_stop_at_cursor() {
        let mut term = terminal(20, 2);
        term.advance(b"\x1b[1;4H\x1bH\x1b[1;1H\tx");
        assert_eq!(term.screen().cell(0, 3).symbol, 'x');
    }
}
