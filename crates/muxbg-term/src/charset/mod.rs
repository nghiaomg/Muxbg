#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Charset {
    #[default]
    Ascii,
    DecSpecial,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharsetState {
    pub g0: Charset,
    pub g1: Charset,
    pub use_g1: bool,
}

impl CharsetState {
    pub fn translate(&self, c: char) -> char {
        let active = if self.use_g1 { self.g1 } else { self.g0 };
        match active {
            Charset::Ascii => c,
            Charset::DecSpecial => dec_special(c),
        }
    }

    pub fn designate(&mut self, slot: u8, charset: Charset) {
        match slot {
            b'(' => self.g0 = charset,
            b')' => self.g1 = charset,
            _ => {}
        }
    }
}

pub fn dec_special(c: char) -> char {
    match c {
        '`' => '◆',
        'a' => '▒',
        'b' => '␉',
        'c' => '␌',
        'd' => '␍',
        'e' => '␊',
        'f' => '°',
        'g' => '±',
        'h' => '␤',
        'i' => '␋',
        'j' => '┘',
        'k' => '┐',
        'l' => '┌',
        'm' => '└',
        'n' => '┼',
        'o' => '⎺',
        'p' => '⎻',
        'q' => '─',
        'r' => '⎼',
        's' => '⎽',
        't' => '├',
        'u' => '┤',
        'v' => '┴',
        'w' => '┬',
        'x' => '│',
        'y' => '≤',
        'z' => '≥',
        '{' => 'π',
        '|' => '≠',
        '}' => '£',
        '~' => '·',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_passthrough() {
        let state = CharsetState::default();
        assert_eq!(state.translate('q'), 'q');
    }

    #[test]
    fn dec_special_box_drawing() {
        let mut state = CharsetState::default();
        state.designate(b'(', Charset::DecSpecial);
        assert_eq!(state.translate('q'), '─');
        assert_eq!(state.translate('x'), '│');
        assert_eq!(state.translate('l'), '┌');
        assert_eq!(state.translate('k'), '┐');
    }

    #[test]
    fn shift_out_uses_g1() {
        let mut state = CharsetState::default();
        state.designate(b')', Charset::DecSpecial);
        state.use_g1 = true;
        assert_eq!(state.translate('q'), '─');
    }
}
