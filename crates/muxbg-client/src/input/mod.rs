use crossterm::event::{KeyCode as TerminalKeyCode, KeyEvent, KeyModifiers};
use muxbg_config::KeyAction;
use muxbg_proto::command::{Command, FocusDir, SplitAxis};
use muxbg_proto::key::{Key, KeyCode, Modifiers};

pub fn to_key(event: KeyEvent) -> Option<Key> {
    let mut modifiers = Modifiers::empty();
    if event.modifiers.contains(KeyModifiers::SHIFT) {
        modifiers.insert(Modifiers::SHIFT);
    }
    if event.modifiers.contains(KeyModifiers::CONTROL) {
        modifiers.insert(Modifiers::CTRL);
    }
    if event.modifiers.contains(KeyModifiers::ALT) {
        modifiers.insert(Modifiers::ALT);
    }
    let mut code = match event.code {
        TerminalKeyCode::Char(c) => KeyCode::Char(c),
        TerminalKeyCode::Enter => KeyCode::Enter,
        TerminalKeyCode::Tab => KeyCode::Tab,
        TerminalKeyCode::BackTab => KeyCode::BackTab,
        TerminalKeyCode::Backspace => KeyCode::Backspace,
        TerminalKeyCode::Esc => KeyCode::Esc,
        TerminalKeyCode::Up => KeyCode::Up,
        TerminalKeyCode::Down => KeyCode::Down,
        TerminalKeyCode::Left => KeyCode::Left,
        TerminalKeyCode::Right => KeyCode::Right,
        TerminalKeyCode::Home => KeyCode::Home,
        TerminalKeyCode::End => KeyCode::End,
        TerminalKeyCode::PageUp => KeyCode::PageUp,
        TerminalKeyCode::PageDown => KeyCode::PageDown,
        TerminalKeyCode::Insert => KeyCode::Insert,
        TerminalKeyCode::Delete => KeyCode::Delete,
        TerminalKeyCode::F(number) => KeyCode::F(number),
        _ => return None,
    };
    if let KeyCode::Char(c) = code {
        let value = c as u32;
        if (1..=26).contains(&value) && !modifiers.contains(Modifiers::CTRL) {
            modifiers.insert(Modifiers::CTRL);
            code = KeyCode::Char(char::from_u32(value + 96)?);
        }
    }
    Some(Key::new(code, modifiers))
}

pub fn action_command(action: KeyAction) -> Option<Command> {
    match action {
        KeyAction::Detach | KeyAction::CopyMode => None,
        KeyAction::NewWindow => Some(Command::NewWindow),
        KeyAction::SplitVertical => Some(Command::SplitPane {
            axis: SplitAxis::Columns,
        }),
        KeyAction::SplitHorizontal => Some(Command::SplitPane {
            axis: SplitAxis::Rows,
        }),
        KeyAction::ClosePane => Some(Command::ClosePane),
        KeyAction::FocusLeft => Some(Command::Focus {
            dir: FocusDir::Left,
        }),
        KeyAction::FocusRight => Some(Command::Focus {
            dir: FocusDir::Right,
        }),
        KeyAction::FocusUp => Some(Command::Focus { dir: FocusDir::Up }),
        KeyAction::FocusDown => Some(Command::Focus {
            dir: FocusDir::Down,
        }),
        KeyAction::ResizeLeft => Some(Command::ResizePane {
            dir: FocusDir::Left,
            amount: 1,
        }),
        KeyAction::ResizeRight => Some(Command::ResizePane {
            dir: FocusDir::Right,
            amount: 1,
        }),
        KeyAction::ResizeUp => Some(Command::ResizePane {
            dir: FocusDir::Up,
            amount: 1,
        }),
        KeyAction::ResizeDown => Some(Command::ResizePane {
            dir: FocusDir::Down,
            amount: 1,
        }),
        KeyAction::Zoom => Some(Command::Zoom),
        KeyAction::NextWindow => Some(Command::NextWindow { forward: true }),
        KeyAction::PrevWindow => Some(Command::NextWindow { forward: false }),
        KeyAction::SelectWindow(index) => Some(Command::SelectWindow {
            index: u32::from(index),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_plain_char() {
        let event = KeyEvent::new(TerminalKeyCode::Char('a'), KeyModifiers::NONE);
        assert_eq!(to_key(event).unwrap(), Key::char('a'));
    }

    #[test]
    fn maps_ctrl_char() {
        let event = KeyEvent::new(TerminalKeyCode::Char('b'), KeyModifiers::CONTROL);
        assert_eq!(to_key(event).unwrap(), Key::ctrl('b'));
    }

    #[test]
    fn normalizes_control_codepoints() {
        let event = KeyEvent::new(TerminalKeyCode::Char('\u{2}'), KeyModifiers::NONE);
        assert_eq!(to_key(event).unwrap(), Key::ctrl('b'));
    }

    #[test]
    fn maps_named_keys() {
        let event = KeyEvent::new(TerminalKeyCode::Left, KeyModifiers::NONE);
        assert_eq!(to_key(event).unwrap().code, KeyCode::Left);
        let event = KeyEvent::new(TerminalKeyCode::F(7), KeyModifiers::ALT);
        let key = to_key(event).unwrap();
        assert_eq!(key.code, KeyCode::F(7));
        assert!(key.modifiers.contains(Modifiers::ALT));
    }

    #[test]
    fn unmapped_keys_are_none() {
        let event = KeyEvent::new(TerminalKeyCode::Null, KeyModifiers::NONE);
        assert_eq!(to_key(event), None);
    }

    #[test]
    fn actions_map_to_commands() {
        assert_eq!(
            action_command(KeyAction::SplitVertical),
            Some(Command::SplitPane {
                axis: SplitAxis::Columns
            })
        );
        assert_eq!(action_command(KeyAction::Detach), None);
        assert_eq!(
            action_command(KeyAction::SelectWindow(3)),
            Some(Command::SelectWindow { index: 3 })
        );
        assert_eq!(
            action_command(KeyAction::FocusUp),
            Some(Command::Focus { dir: FocusDir::Up })
        );
    }
}
