use muxbg_proto::cell::Cell;
use muxbg_proto::color::{Attrs, Color};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pen {
    pub fg: Color,
    pub bg: Color,
    pub attrs: Attrs,
}

impl Pen {
    pub fn cell(&self, symbol: char) -> Cell {
        Cell::new(symbol, self.fg, self.bg, self.attrs)
    }

    pub fn erase_cell(&self) -> Cell {
        Cell::blank_with(self.bg)
    }

    pub fn reset(&mut self) {
        *self = Pen::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erase_keeps_background_only() {
        let pen = Pen {
            fg: Color::Indexed(1),
            bg: Color::Indexed(4),
            attrs: Attrs::BOLD,
        };
        let cell = pen.erase_cell();
        assert_eq!(cell.bg, Color::Indexed(4));
        assert_eq!(cell.fg, Color::Default);
        assert!(cell.attrs.is_empty());
    }

    #[test]
    fn print_carries_full_pen() {
        let pen = Pen {
            fg: Color::Rgb(1, 2, 3),
            bg: Color::Indexed(9),
            attrs: Attrs::UNDERLINE,
        };
        let cell = pen.cell('x');
        assert_eq!(cell.symbol, 'x');
        assert_eq!(cell.fg, Color::Rgb(1, 2, 3));
        assert_eq!(cell.bg, Color::Indexed(9));
        assert!(cell.attrs.contains(Attrs::UNDERLINE));
    }
}
