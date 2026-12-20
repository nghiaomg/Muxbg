use serde::{Deserialize, Serialize};

use crate::color::{Attrs, Color};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cell {
    pub symbol: char,
    pub combining: Option<Box<str>>,
    pub fg: Color,
    pub bg: Color,
    pub attrs: Attrs,
}

impl Cell {
    pub const CONTINUATION: char = '\0';

    pub fn blank() -> Self {
        Self::blank_with(Color::Default)
    }

    pub fn blank_with(bg: Color) -> Self {
        Self {
            symbol: ' ',
            combining: None,
            fg: Color::Default,
            bg,
            attrs: Attrs::default(),
        }
    }

    pub fn continuation(bg: Color) -> Self {
        Self {
            symbol: Self::CONTINUATION,
            combining: None,
            fg: Color::Default,
            bg,
            attrs: Attrs::default(),
        }
    }

    pub fn new(symbol: char, fg: Color, bg: Color, attrs: Attrs) -> Self {
        Self {
            symbol,
            combining: None,
            fg,
            bg,
            attrs,
        }
    }

    pub fn is_continuation(&self) -> bool {
        self.symbol == Self::CONTINUATION
    }

    pub fn is_blank(&self) -> bool {
        self.symbol == ' '
            && self.combining.is_none()
            && self.bg == Color::Default
            && self.attrs.is_empty()
    }

    pub fn push_combining(&mut self, c: char) {
        match &mut self.combining {
            Some(existing) => {
                let mut text = existing.to_string();
                text.push(c);
                *existing = text.into_boxed_str();
            }
            None => {
                self.combining = Some(c.to_string().into_boxed_str());
            }
        }
    }

    pub fn text(&self) -> String {
        let mut text = String::new();
        if !self.is_continuation() {
            text.push(self.symbol);
        }
        if let Some(combining) = &self.combining {
            text.push_str(combining);
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_cells_are_blank() {
        assert!(Cell::blank().is_blank());
        assert!(!Cell::continuation(Color::Indexed(1)).is_blank());
        assert!(Cell::continuation(Color::Indexed(1)).is_continuation());
    }

    #[test]
    fn combining_joins_symbol() {
        let mut cell = Cell::new('e', Color::Default, Color::Default, Attrs::default());
        cell.push_combining('\u{301}');
        cell.push_combining('\u{323}');
        assert_eq!(cell.text(), "e\u{301}\u{323}");
    }

    #[test]
    fn continuation_has_no_text() {
        assert_eq!(Cell::continuation(Color::Default).text(), "");
    }
}
