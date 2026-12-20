use muxbg_proto::color::{Attrs, Color};
use vte::Params;

use crate::pen::Pen;
use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn sgr(&mut self, params: &Params) {
        let values: Vec<u16> = params
            .iter()
            .flat_map(|group| group.iter().copied())
            .collect();
        if values.is_empty() {
            self.pen = Pen::default();
            return;
        }
        let mut index = 0;
        while index < values.len() {
            let value = values[index];
            match value {
                0 => self.pen = Pen::default(),
                1 => self.pen.attrs.insert(Attrs::BOLD),
                2 => self.pen.attrs.insert(Attrs::DIM),
                3 => self.pen.attrs.insert(Attrs::ITALIC),
                4 => self.pen.attrs.insert(Attrs::UNDERLINE),
                5 | 6 => self.pen.attrs.insert(Attrs::BLINK),
                7 => self.pen.attrs.insert(Attrs::REVERSE),
                8 => self.pen.attrs.insert(Attrs::HIDDEN),
                9 => self.pen.attrs.insert(Attrs::STRIKETHROUGH),
                21 => self.pen.attrs.insert(Attrs::UNDERLINE),
                22 => {
                    self.pen.attrs.remove(Attrs::BOLD);
                    self.pen.attrs.remove(Attrs::DIM);
                }
                23 => self.pen.attrs.remove(Attrs::ITALIC),
                24 => self.pen.attrs.remove(Attrs::UNDERLINE),
                25 => self.pen.attrs.remove(Attrs::BLINK),
                27 => self.pen.attrs.remove(Attrs::REVERSE),
                28 => self.pen.attrs.remove(Attrs::HIDDEN),
                29 => self.pen.attrs.remove(Attrs::STRIKETHROUGH),
                30..=37 => self.pen.fg = Color::Indexed((value - 30) as u8),
                38 => {
                    if let Some((color, used)) = extended_color(&values[index..]) {
                        self.pen.fg = color;
                        index += used - 1;
                    }
                }
                39 => self.pen.fg = Color::Default,
                40..=47 => self.pen.bg = Color::Indexed((value - 40) as u8),
                48 => {
                    if let Some((color, used)) = extended_color(&values[index..]) {
                        self.pen.bg = color;
                        index += used - 1;
                    }
                }
                49 => self.pen.bg = Color::Default,
                90..=97 => self.pen.fg = Color::Indexed((value - 90 + 8) as u8),
                100..=107 => self.pen.bg = Color::Indexed((value - 100 + 8) as u8),
                _ => {}
            }
            index += 1;
        }
    }
}

fn extended_color(values: &[u16]) -> Option<(Color, usize)> {
    match values.get(1)? {
        5 => Some((Color::Indexed(*values.get(2)? as u8), 3)),
        2 => Some((
            Color::Rgb(
                *values.get(2)? as u8,
                *values.get(3)? as u8,
                *values.get(4)? as u8,
            ),
            5,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::terminal;
    use muxbg_proto::color::{Attrs, Color};

    #[test]
    fn basic_colors() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[31;42m");
        assert_eq!(term.pen.fg, Color::Indexed(1));
        assert_eq!(term.pen.bg, Color::Indexed(2));
    }

    #[test]
    fn bright_colors() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[91;102m");
        assert_eq!(term.pen.fg, Color::Indexed(9));
        assert_eq!(term.pen.bg, Color::Indexed(10));
    }

    #[test]
    fn indexed_256_color() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[38;5;196m");
        assert_eq!(term.pen.fg, Color::Indexed(196));
    }

    #[test]
    fn truecolor() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[38;2;1;2;3m\x1b[48;2;4;5;6m");
        assert_eq!(term.pen.fg, Color::Rgb(1, 2, 3));
        assert_eq!(term.pen.bg, Color::Rgb(4, 5, 6));
    }

    #[test]
    fn colon_subparameters() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[38:2:10:20:30m");
        assert_eq!(term.pen.fg, Color::Rgb(10, 20, 30));
    }

    #[test]
    fn attributes_and_reset() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[1;3;4m");
        assert!(term.pen.attrs.contains(Attrs::BOLD));
        assert!(term.pen.attrs.contains(Attrs::ITALIC));
        assert!(term.pen.attrs.contains(Attrs::UNDERLINE));
        term.advance(b"\x1b[0m");
        assert!(term.pen.attrs.is_empty());
        assert_eq!(term.pen.fg, Color::Default);
    }

    #[test]
    fn explicit_resets() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[1;4;31;42m\x1b[22;24;39;49m");
        assert!(term.pen.attrs.is_empty());
        assert_eq!(term.pen.fg, Color::Default);
        assert_eq!(term.pen.bg, Color::Default);
    }

    #[test]
    fn empty_sgr_resets() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[31m\x1b[m");
        assert_eq!(term.pen.fg, Color::Default);
    }
}
