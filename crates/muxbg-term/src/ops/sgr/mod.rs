use muxbg_proto::color::{Attrs, Color};
use vte::Params;

use crate::pen::Pen;
use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn sgr(&mut self, params: &Params) {
        // Each group is one parameter followed by its colon-separated subparameters.
        let groups: Vec<&[u16]> = params.iter().collect();
        if groups.is_empty() {
            self.pen = Pen::default();
            return;
        }
        let mut index = 0;
        while index < groups.len() {
            let group = groups[index];
            index += 1;
            let value = group.first().copied().unwrap_or(0);
            match value {
                0 => self.pen = Pen::default(),
                1 => self.pen.attrs.insert(Attrs::BOLD),
                2 => self.pen.attrs.insert(Attrs::DIM),
                3 => self.pen.attrs.insert(Attrs::ITALIC),
                4 if group.get(1) == Some(&0) => self.pen.attrs.remove(Attrs::UNDERLINE),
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
                    if let Some(color) = extended_color(group, &groups, &mut index) {
                        self.pen.fg = color;
                    }
                }
                39 => self.pen.fg = Color::Default,
                40..=47 => self.pen.bg = Color::Indexed((value - 40) as u8),
                48 => {
                    if let Some(color) = extended_color(group, &groups, &mut index) {
                        self.pen.bg = color;
                    }
                }
                // Underline color is not drawn, but its values must not be read as styles.
                58 => {
                    extended_color(group, &groups, &mut index);
                }
                49 => self.pen.bg = Color::Default,
                90..=97 => self.pen.fg = Color::Indexed((value - 90 + 8) as u8),
                100..=107 => self.pen.bg = Color::Indexed((value - 100 + 8) as u8),
                _ => {}
            }
        }
    }
}

/// Reads the color of SGR 38, 48 or 58, in either the colon or the semicolon form.
/// The semicolon form spreads over the following groups, which `index` then skips.
fn extended_color(group: &[u16], groups: &[&[u16]], index: &mut usize) -> Option<Color> {
    if let [_, mode, rest @ ..] = group {
        // `38:2::r:g:b` carries a color space field ahead of the channels.
        let rgb = if rest.len() > 3 { &rest[1..] } else { rest };
        return match mode {
            5 => Some(Color::Indexed(*rest.first()? as u8)),
            2 => rgb_color(rgb),
            _ => None,
        };
    }
    let mut next = || {
        let value = groups.get(*index)?.first().copied();
        *index += 1;
        value
    };
    match next()? {
        5 => Some(Color::Indexed(next()? as u8)),
        2 => rgb_color(&[next()?, next()?, next()?]),
        _ => None,
    }
}

fn rgb_color(channels: &[u16]) -> Option<Color> {
    match channels {
        [r, g, b, ..] => Some(Color::Rgb(*r as u8, *g as u8, *b as u8)),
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
    fn keyboard_mode_sequences_are_not_styles() {
        for sequence in [&b"\x1b[>4;2m"[..], b"\x1b[>4;1m", b"\x1b[?4m"] {
            let mut term = terminal(5, 2);
            term.advance(sequence);
            assert!(term.pen.attrs.is_empty(), "{sequence:?}");
        }
    }

    #[test]
    fn underline_style_zero_turns_underline_off() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[31;4m\x1b[4:0m");
        assert!(term.pen.attrs.is_empty());
        assert_eq!(term.pen.fg, Color::Indexed(1));
    }

    #[test]
    fn underline_styles_stay_underline_only() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[4:3m");
        assert_eq!(term.pen.attrs, Attrs::UNDERLINE);
    }

    #[test]
    fn underline_color_is_skipped() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[31m\x1b[58:2::4:5:7m\x1b[58;5;4m\x1b[58;2;0;4;7;1m");
        assert_eq!(term.pen.attrs, Attrs::BOLD);
        assert_eq!(term.pen.fg, Color::Indexed(1));
    }

    #[test]
    fn colon_color_with_colorspace_field() {
        let mut term = terminal(5, 2);
        term.advance(b"\x1b[38:2::10:20:30m\x1b[48:5:7m");
        assert_eq!(term.pen.fg, Color::Rgb(10, 20, 30));
        assert_eq!(term.pen.bg, Color::Indexed(7));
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
