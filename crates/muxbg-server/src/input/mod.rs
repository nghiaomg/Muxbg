use muxbg_proto::key::{Key, KeyCode, Modifiers};
use muxbg_proto::mouse::{MouseButton, MouseKind};
use muxbg_term::{MouseModes, Terminal};

const WHEEL_LINES: usize = 3;

/// What a mouse event over a pane does.
#[derive(Debug, PartialEq, Eq)]
pub enum MouseEffect {
    /// Bytes for the program in the pane.
    Send(Vec<u8>),
    /// Lines to move through the pane's history, positive towards older.
    History(i32),
    Ignore,
}

/// `col` and `row` are zero-based and relative to the pane.
pub fn route_mouse(
    term: &Terminal,
    kind: MouseKind,
    col: u16,
    row: u16,
    modifiers: Modifiers,
) -> MouseEffect {
    let modes = term.modes().mouse;
    // While history is on screen, the pointer is not over what the program drew.
    if term.scroll_offset() == 0 && modes.enabled() {
        return mouse_report(modes, kind, col, row, modifiers)
            .map_or(MouseEffect::Ignore, MouseEffect::Send);
    }
    let older = match kind {
        MouseKind::ScrollUp => true,
        MouseKind::ScrollDown => false,
        _ => return MouseEffect::Ignore,
    };
    if term.alternate_screen() {
        // A full-screen program has no history here, so the wheel moves inside it.
        let code = if older { KeyCode::Up } else { KeyCode::Down };
        let key = Key::new(code, Modifiers::empty());
        MouseEffect::Send(encode_key(key, term.application_cursor()).repeat(WHEEL_LINES))
    } else {
        let lines = WHEEL_LINES as i32;
        MouseEffect::History(if older { lines } else { -lines })
    }
}

/// The report in the encoding the program chose, or `None` when its mode skips the event.
fn mouse_report(
    modes: MouseModes,
    kind: MouseKind,
    col: u16,
    row: u16,
    modifiers: Modifiers,
) -> Option<Vec<u8>> {
    let wanted = match kind {
        _ if modes.any => true,
        _ if modes.button => kind != MouseKind::Move,
        _ if modes.normal => !matches!(kind, MouseKind::Move | MouseKind::Drag(_)),
        _ => matches!(kind, MouseKind::Press(_)),
    };
    if !wanted {
        return None;
    }
    let button = |button| match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    };
    let mut code: u32 = match kind {
        MouseKind::Press(pressed) | MouseKind::Release(pressed) => button(pressed),
        MouseKind::Drag(held) => 32 + button(held),
        MouseKind::Move => 35,
        MouseKind::ScrollUp => 64,
        MouseKind::ScrollDown => 65,
        MouseKind::ScrollLeft => 66,
        MouseKind::ScrollRight => 67,
    };
    // X10 reports carry no modifiers.
    if modes.any || modes.button || modes.normal {
        for (modifier, bit) in [
            (Modifiers::SHIFT, 4),
            (Modifiers::ALT, 8),
            (Modifiers::CTRL, 16),
        ] {
            if modifiers.contains(modifier) {
                code += bit;
            }
        }
    }
    let release = matches!(kind, MouseKind::Release(_));
    let (x, y) = (u32::from(col) + 1, u32::from(row) + 1);
    if modes.sgr {
        let end = if release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{x};{y}{end}").into_bytes());
    }
    // The other encodings cannot say which button was released.
    if release {
        code = code - (code & 3) + 3;
    }
    if modes.urxvt {
        return Some(format!("\x1b[{};{x};{y}M", code + 32).into_bytes());
    }
    let mut bytes = b"\x1b[M".to_vec();
    for value in [code + 32, x + 32, y + 32] {
        if modes.utf8 {
            let mut buffer = [0u8; 4];
            let text = char::from_u32(value)?.encode_utf8(&mut buffer);
            bytes.extend_from_slice(text.as_bytes());
        } else {
            bytes.push(u8::try_from(value).ok()?);
        }
    }
    Some(bytes)
}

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

#[cfg(test)]
mod mouse_tests {
    use super::*;

    const LEFT: MouseKind = MouseKind::Press(MouseButton::Left);

    fn term(setup: &[u8]) -> Terminal {
        let mut term = Terminal::new(muxbg_proto::geometry::Size::new(20, 4), 100);
        term.advance(setup);
        term
    }

    fn route(term: &Terminal, kind: MouseKind) -> MouseEffect {
        route_mouse(term, kind, 4, 2, Modifiers::empty())
    }

    fn sent(bytes: &[u8]) -> MouseEffect {
        MouseEffect::Send(bytes.to_vec())
    }

    #[test]
    fn sgr_reports_press_release_and_wheel() {
        let term = term(b"\x1b[?1000h\x1b[?1006h");
        assert_eq!(route(&term, LEFT), sent(b"\x1b[<0;5;3M"));
        let release = MouseKind::Release(MouseButton::Right);
        assert_eq!(route(&term, release), sent(b"\x1b[<2;5;3m"));
        assert_eq!(route(&term, MouseKind::ScrollDown), sent(b"\x1b[<65;5;3M"));
    }

    #[test]
    fn legacy_reports_are_offset_bytes() {
        let term = term(b"\x1b[?1000h");
        assert_eq!(route(&term, LEFT), sent(b"\x1b[M %#"));
        let release = MouseKind::Release(MouseButton::Right);
        assert_eq!(route(&term, release), sent(b"\x1b[M#%#"));
    }

    #[test]
    fn each_mode_reports_only_its_events() {
        let drag = MouseKind::Drag(MouseButton::Left);
        let normal = term(b"\x1b[?1000h");
        assert_eq!(route(&normal, drag), MouseEffect::Ignore);
        let button = term(b"\x1b[?1002h\x1b[?1006h");
        assert_eq!(route(&button, drag), sent(b"\x1b[<32;5;3M"));
        assert_eq!(route(&button, MouseKind::Move), MouseEffect::Ignore);
        let any = term(b"\x1b[?1003h\x1b[?1006h");
        assert_eq!(route(&any, MouseKind::Move), sent(b"\x1b[<35;5;3M"));
    }

    #[test]
    fn wheel_without_mouse_mode_moves_history_or_the_program() {
        assert_eq!(
            route(&term(b""), MouseKind::ScrollUp),
            MouseEffect::History(3)
        );
        assert_eq!(route(&term(b""), LEFT), MouseEffect::Ignore);
        let full_screen = term(b"\x1b[?1049h");
        assert_eq!(
            route(&full_screen, MouseKind::ScrollDown),
            sent(b"\x1b[B\x1b[B\x1b[B")
        );
    }

    #[test]
    fn scrolled_back_pane_keeps_the_wheel() {
        let mut term = term(b"1\r\n2\r\n3\r\n4\r\n5\x1b[?1000h");
        term.scroll(1);
        assert_eq!(
            route(&term, MouseKind::ScrollDown),
            MouseEffect::History(-3)
        );
    }
}
