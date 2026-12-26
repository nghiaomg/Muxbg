use muxbg_proto::key::{Key, KeyCode, Modifiers};

use crate::config::Keybinds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Detach,
    NewWindow,
    SplitVertical,
    SplitHorizontal,
    ClosePane,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    ResizeLeft,
    ResizeRight,
    ResizeUp,
    ResizeDown,
    Zoom,
    NextWindow,
    PrevWindow,
    CopyMode,
    RenameWindow,
    RenameSession,
    SelectWindow(u8),
}

#[derive(Clone, Debug, Default)]
pub struct KeyTable {
    entries: Vec<(Key, KeyAction)>,
}

impl KeyTable {
    pub fn action_for(&self, key: Key) -> Option<KeyAction> {
        self.entries
            .iter()
            .find(|(candidate, _)| *candidate == key)
            .map(|(_, action)| *action)
    }

    pub fn key_for(&self, action: KeyAction) -> Option<Key> {
        self.entries
            .iter()
            .find(|(_, candidate)| *candidate == action)
            .map(|(key, _)| *key)
    }

    pub fn entries(&self) -> &[(Key, KeyAction)] {
        &self.entries
    }
}

pub fn parse_key(spec: &str) -> Result<Key, String> {
    let mut modifiers = Modifiers::empty();
    let mut rest = spec.trim();
    if rest.is_empty() {
        return Err("empty key".to_string());
    }
    loop {
        if let Some(tail) = rest.strip_prefix("C-").or_else(|| rest.strip_prefix("c-")) {
            modifiers.insert(Modifiers::CTRL);
            rest = tail;
        } else if let Some(tail) = rest
            .strip_prefix("M-")
            .or_else(|| rest.strip_prefix("m-"))
            .or_else(|| rest.strip_prefix("A-"))
        {
            modifiers.insert(Modifiers::ALT);
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("S-").or_else(|| rest.strip_prefix("s-")) {
            modifiers.insert(Modifiers::SHIFT);
            rest = tail;
        } else {
            break;
        }
    }
    if rest.is_empty() {
        return Err("key has modifiers but no key".to_string());
    }
    let mut chars = rest.chars();
    let first = chars.next().unwrap();
    let code = if chars.next().is_none() {
        KeyCode::Char(first)
    } else {
        named_key(rest).ok_or_else(|| format!("unknown key name: {rest}"))?
    };
    Ok(Key::new(code, modifiers))
}

fn named_key(name: &str) -> Option<KeyCode> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "enter" | "return" => Some(KeyCode::Enter),
        "tab" => Some(KeyCode::Tab),
        "btab" | "backtab" => Some(KeyCode::BackTab),
        "space" => Some(KeyCode::Char(' ')),
        "esc" | "escape" => Some(KeyCode::Esc),
        "backspace" | "bs" => Some(KeyCode::Backspace),
        "up" => Some(KeyCode::Up),
        "down" => Some(KeyCode::Down),
        "left" => Some(KeyCode::Left),
        "right" => Some(KeyCode::Right),
        "home" => Some(KeyCode::Home),
        "end" => Some(KeyCode::End),
        "pageup" | "pgup" => Some(KeyCode::PageUp),
        "pagedown" | "pgdn" => Some(KeyCode::PageDown),
        "insert" | "ins" => Some(KeyCode::Insert),
        "delete" | "del" => Some(KeyCode::Delete),
        other => other
            .strip_prefix('f')
            .and_then(|number| number.parse::<u8>().ok())
            .filter(|number| (1..=12).contains(number))
            .map(KeyCode::F),
    }
}

pub fn build_table(binds: &Keybinds) -> Result<KeyTable, Vec<(String, String, String)>> {
    let specs = [
        ("detach", &binds.detach, KeyAction::Detach),
        ("new-window", &binds.new_window, KeyAction::NewWindow),
        (
            "split-vertical",
            &binds.split_vertical,
            KeyAction::SplitVertical,
        ),
        (
            "split-horizontal",
            &binds.split_horizontal,
            KeyAction::SplitHorizontal,
        ),
        ("close-pane", &binds.close_pane, KeyAction::ClosePane),
        ("focus-left", &binds.focus_left, KeyAction::FocusLeft),
        ("focus-right", &binds.focus_right, KeyAction::FocusRight),
        ("focus-up", &binds.focus_up, KeyAction::FocusUp),
        ("focus-down", &binds.focus_down, KeyAction::FocusDown),
        ("resize-left", &binds.resize_left, KeyAction::ResizeLeft),
        ("resize-right", &binds.resize_right, KeyAction::ResizeRight),
        ("resize-up", &binds.resize_up, KeyAction::ResizeUp),
        ("resize-down", &binds.resize_down, KeyAction::ResizeDown),
        ("zoom", &binds.zoom, KeyAction::Zoom),
        ("next-window", &binds.next_window, KeyAction::NextWindow),
        ("prev-window", &binds.prev_window, KeyAction::PrevWindow),
        ("copy-mode", &binds.copy_mode, KeyAction::CopyMode),
        (
            "rename-window",
            &binds.rename_window,
            KeyAction::RenameWindow,
        ),
        (
            "rename-session",
            &binds.rename_session,
            KeyAction::RenameSession,
        ),
    ];
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    for (field, spec, action) in specs {
        match parse_key(spec) {
            Ok(key) => entries.push((key, action)),
            Err(message) => errors.push((field.to_string(), spec.to_string(), message)),
        }
    }
    // Appended last so that a configured binding on a digit wins.
    entries.extend((0..=9u8).map(|index| {
        let digit = char::from(b'0' + index);
        (Key::char(digit), KeyAction::SelectWindow(index))
    }));
    if errors.is_empty() {
        Ok(KeyTable { entries })
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_char() {
        assert_eq!(parse_key("d").unwrap(), Key::char('d'));
        assert_eq!(parse_key("%").unwrap(), Key::char('%'));
    }

    #[test]
    fn parses_modifiers() {
        let key = parse_key("C-b").unwrap();
        assert_eq!(key.code, KeyCode::Char('b'));
        assert!(key.modifiers.contains(Modifiers::CTRL));
        let key = parse_key("M-C-x").unwrap();
        assert!(key.modifiers.contains(Modifiers::ALT));
        assert!(key.modifiers.contains(Modifiers::CTRL));
    }

    #[test]
    fn parses_named_keys() {
        assert_eq!(parse_key("Left").unwrap().code, KeyCode::Left);
        assert_eq!(parse_key("F5").unwrap().code, KeyCode::F(5));
        assert_eq!(parse_key("Space").unwrap().code, KeyCode::Char(' '));
    }

    #[test]
    fn rejects_invalid() {
        assert!(parse_key("").is_err());
        assert!(parse_key("C-").is_err());
        assert!(parse_key("NotAKey").is_err());
        assert!(parse_key("F13").is_err());
    }

    #[test]
    fn default_table_has_splits() {
        let table = build_table(&Keybinds::default()).unwrap();
        assert_eq!(
            table.action_for(Key::char('%')),
            Some(KeyAction::SplitVertical)
        );
        assert_eq!(
            table.action_for(Key::char('"')),
            Some(KeyAction::SplitHorizontal)
        );
        assert_eq!(table.action_for(Key::char('d')), Some(KeyAction::Detach));
        assert_eq!(table.action_for(Key::char('q')), None);
    }

    #[test]
    fn digits_select_windows() {
        let table = build_table(&Keybinds::default()).unwrap();
        assert_eq!(
            table.action_for(Key::char('0')),
            Some(KeyAction::SelectWindow(0))
        );
        assert_eq!(
            table.action_for(Key::char('9')),
            Some(KeyAction::SelectWindow(9))
        );
    }

    #[test]
    fn configured_digit_overrides_window_selection() {
        let binds = Keybinds {
            zoom: "1".to_string(),
            ..Keybinds::default()
        };
        let table = build_table(&binds).unwrap();
        assert_eq!(table.action_for(Key::char('1')), Some(KeyAction::Zoom));
    }

    #[test]
    fn duplicate_bindings_keep_first() {
        let binds = Keybinds {
            detach: "x".to_string(),
            ..Keybinds::default()
        };
        let table = build_table(&binds).unwrap();
        assert_eq!(table.action_for(Key::char('x')), Some(KeyAction::Detach));
        assert_eq!(table.action_for(Key::char('d')), None);
    }

    #[test]
    fn reports_invalid_specs() {
        let binds = Keybinds {
            zoom: "NotAKey".to_string(),
            ..Keybinds::default()
        };
        let errors = build_table(&binds).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, "zoom");
    }

    #[test]
    fn reverse_lookup() {
        let table = build_table(&Keybinds::default()).unwrap();
        assert_eq!(table.key_for(KeyAction::Zoom), Some(Key::char('z')));
    }
}
