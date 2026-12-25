use muxbg_proto::key::{Key, KeyCode, Modifiers};

pub fn encode_key(key: Key, application_cursor: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    let modifiers = key.modifiers;
    // Keys without a modifier parameter carry Alt as a leading escape.
    let takes_escape_prefix = matches!(
        key.code,
        KeyCode::Char(_)
            | KeyCode::Enter
            | KeyCode::Tab
            | KeyCode::BackTab
            | KeyCode::Backspace
            | KeyCode::Esc
    );
    if takes_escape_prefix && modifiers.contains(Modifiers::ALT) {
        bytes.push(0x1b);
    }
    match key.code {
        KeyCode::Char(c) => encode_char(c, modifiers, &mut bytes),
        KeyCode::Enter => bytes.push(b'\r'),
        KeyCode::Tab => bytes.push(b'\t'),
        KeyCode::BackTab => bytes.extend_from_slice(b"\x1b[Z"),
        KeyCode::Backspace => bytes.push(0x7f),
        KeyCode::Esc => bytes.push(0x1b),
        KeyCode::Up => cursor_key(&mut bytes, b'A', application_cursor, modifiers),
        KeyCode::Down => cursor_key(&mut bytes, b'B', application_cursor, modifiers),
        KeyCode::Right => cursor_key(&mut bytes, b'C', application_cursor, modifiers),
        KeyCode::Left => cursor_key(&mut bytes, b'D', application_cursor, modifiers),
        KeyCode::Home => cursor_key(&mut bytes, b'H', application_cursor, modifiers),
        KeyCode::End => cursor_key(&mut bytes, b'F', application_cursor, modifiers),
        KeyCode::Insert => tilde_key(&mut bytes, 2, modifiers),
        KeyCode::Delete => tilde_key(&mut bytes, 3, modifiers),
        KeyCode::PageUp => tilde_key(&mut bytes, 5, modifiers),
        KeyCode::PageDown => tilde_key(&mut bytes, 6, modifiers),
        KeyCode::F(number) => function_key(&mut bytes, number, modifiers),
    }
    bytes
}

fn encode_char(c: char, modifiers: Modifiers, bytes: &mut Vec<u8>) {
    if modifiers.contains(Modifiers::CTRL) {
        if let Some(control) = control_byte(c) {
            bytes.push(control);
            return;
        }
    }
    let mut buffer = [0u8; 4];
    bytes.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
}

fn control_byte(c: char) -> Option<u8> {
    match c {
        'a'..='z' => Some(c as u8 - b'a' + 1),
        'A'..='Z' => Some(c as u8 - b'A' + 1),
        '@' | ' ' => Some(0),
        '[' => Some(27),
        '\\' => Some(28),
        ']' => Some(29),
        '^' => Some(30),
        '_' => Some(31),
        '?' => Some(127),
        _ => None,
    }
}

fn modifier_code(modifiers: Modifiers) -> u8 {
    let mut code = 1;
    if modifiers.contains(Modifiers::SHIFT) {
        code += 1;
    }
    if modifiers.contains(Modifiers::ALT) {
        code += 2;
    }
    if modifiers.contains(Modifiers::CTRL) {
        code += 4;
    }
    code
}

fn cursor_key(bytes: &mut Vec<u8>, final_byte: u8, application: bool, modifiers: Modifiers) {
    let modifier = modifier_code(modifiers);
    if modifier <= 1 {
        if application {
            bytes.extend_from_slice(&[0x1b, b'O', final_byte]);
        } else {
            bytes.extend_from_slice(&[0x1b, b'[', final_byte]);
        }
    } else {
        bytes.extend_from_slice(format!("\x1b[1;{modifier}{}", final_byte as char).as_bytes());
    }
}

fn tilde_key(bytes: &mut Vec<u8>, code: u8, modifiers: Modifiers) {
    let modifier = modifier_code(modifiers);
    if modifier <= 1 {
        bytes.extend_from_slice(format!("\x1b[{code}~").as_bytes());
    } else {
        bytes.extend_from_slice(format!("\x1b[{code};{modifier}~").as_bytes());
    }
}

fn function_key(bytes: &mut Vec<u8>, number: u8, modifiers: Modifiers) {
    let modifier = modifier_code(modifiers);
    let sequence = match number {
        1..=4 => {
            let final_byte = b'P' + (number - 1);
            if modifier <= 1 {
                format!("\x1bO{}", final_byte as char)
            } else {
                format!("\x1b[1;{modifier}{}", final_byte as char)
            }
        }
        5 => tilde_sequence(15, modifier),
        6 => tilde_sequence(17, modifier),
        7 => tilde_sequence(18, modifier),
        8 => tilde_sequence(19, modifier),
        9 => tilde_sequence(20, modifier),
        10 => tilde_sequence(21, modifier),
        11 => tilde_sequence(23, modifier),
        12 => tilde_sequence(24, modifier),
        _ => String::new(),
    };
    bytes.extend_from_slice(sequence.as_bytes());
}

fn tilde_sequence(code: u8, modifier: u8) -> String {
    if modifier <= 1 {
        format!("\x1b[{code}~")
    } else {
        format!("\x1b[{code};{modifier}~")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, modifiers: Modifiers) -> Key {
        Key::new(code, modifiers)
    }

    #[test]
    fn plain_chars_are_utf8() {
        assert_eq!(encode_key(Key::char('a'), false), b"a");
        assert_eq!(encode_key(Key::char('ắ'), false), "ắ".as_bytes());
    }

    #[test]
    fn ctrl_produces_control_bytes() {
        assert_eq!(encode_key(Key::ctrl('c'), false), vec![3]);
        assert_eq!(encode_key(Key::ctrl('a'), false), vec![1]);
        assert_eq!(encode_key(Key::ctrl(' '), false), vec![0]);
    }

    #[test]
    fn alt_prefixes_escape() {
        assert_eq!(
            encode_key(key(KeyCode::Char('x'), Modifiers::ALT), false),
            b"\x1bx"
        );
    }

    #[test]
    fn alt_uses_one_escape_per_key() {
        let alt = |code| encode_key(key(code, Modifiers::ALT), false);
        assert_eq!(alt(KeyCode::Left), b"\x1b[1;3D");
        assert_eq!(alt(KeyCode::PageUp), b"\x1b[5;3~");
        assert_eq!(alt(KeyCode::F(1)), b"\x1b[1;3P");
        assert_eq!(alt(KeyCode::F(5)), b"\x1b[15;3~");
        assert_eq!(alt(KeyCode::Backspace), b"\x1b\x7f");
        assert_eq!(alt(KeyCode::Enter), b"\x1b\r");
    }

    #[test]
    fn arrows_follow_cursor_mode() {
        let up = Key::plain(KeyCode::Up);
        assert_eq!(encode_key(up, false), b"\x1b[A");
        assert_eq!(encode_key(up, true), b"\x1bOA");
    }

    #[test]
    fn modified_arrows_use_csi_form() {
        let up = key(KeyCode::Up, Modifiers::SHIFT);
        assert_eq!(encode_key(up, false), b"\x1b[1;2A");
        let up = key(KeyCode::Up, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(encode_key(up, false), b"\x1b[1;6A");
    }

    #[test]
    fn navigation_keys() {
        assert_eq!(encode_key(Key::plain(KeyCode::PageUp), false), b"\x1b[5~");
        assert_eq!(encode_key(Key::plain(KeyCode::Delete), false), b"\x1b[3~");
        assert_eq!(encode_key(Key::plain(KeyCode::Home), false), b"\x1b[H");
        assert_eq!(encode_key(Key::plain(KeyCode::Home), true), b"\x1bOH");
        assert_eq!(encode_key(Key::plain(KeyCode::BackTab), false), b"\x1b[Z");
    }

    #[test]
    fn function_keys() {
        assert_eq!(encode_key(Key::plain(KeyCode::F(1)), false), b"\x1bOP");
        assert_eq!(encode_key(Key::plain(KeyCode::F(5)), false), b"\x1b[15~");
        assert_eq!(encode_key(Key::plain(KeyCode::F(12)), false), b"\x1b[24~");
        assert_eq!(
            encode_key(key(KeyCode::F(1), Modifiers::SHIFT), false),
            b"\x1b[1;2P"
        );
    }

    #[test]
    fn enter_and_backspace() {
        assert_eq!(encode_key(Key::plain(KeyCode::Enter), false), b"\r");
        assert_eq!(
            encode_key(Key::plain(KeyCode::Backspace), false),
            vec![0x7f]
        );
        assert_eq!(encode_key(Key::plain(KeyCode::Tab), false), b"\t");
        assert_eq!(encode_key(Key::plain(KeyCode::Esc), false), vec![0x1b]);
    }
}
