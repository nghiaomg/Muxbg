use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    pub holder: Holder,
    pub status: Status,
    pub keybinds: Keybinds,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub prefix: String,
    pub scrollback_lines: usize,
    pub shell: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Holder {
    pub ring_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Status {
    pub enabled: bool,
    pub left: String,
    pub right: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct Keybinds {
    pub detach: String,
    pub new_window: String,
    pub split_vertical: String,
    pub split_horizontal: String,
    pub close_pane: String,
    pub focus_left: String,
    pub focus_right: String,
    pub focus_up: String,
    pub focus_down: String,
    pub resize_left: String,
    pub resize_right: String,
    pub resize_up: String,
    pub resize_down: String,
    pub zoom: String,
    pub next_window: String,
    pub prev_window: String,
    pub copy_mode: String,
    pub rename_window: String,
    pub rename_session: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            prefix: "C-b".to_string(),
            scrollback_lines: 10_000,
            shell: None,
        }
    }
}

impl Default for Holder {
    fn default() -> Self {
        Self {
            ring_bytes: 4 * 1024 * 1024,
        }
    }
}

impl Default for Status {
    fn default() -> Self {
        Self {
            enabled: true,
            left: "{session} {windows}".to_string(),
            right: "{time}".to_string(),
        }
    }
}

impl Default for Keybinds {
    fn default() -> Self {
        Self {
            detach: "d".to_string(),
            new_window: "c".to_string(),
            split_vertical: "%".to_string(),
            split_horizontal: "\"".to_string(),
            close_pane: "x".to_string(),
            focus_left: "Left".to_string(),
            focus_right: "Right".to_string(),
            focus_up: "Up".to_string(),
            focus_down: "Down".to_string(),
            resize_left: "C-Left".to_string(),
            resize_right: "C-Right".to_string(),
            resize_up: "C-Up".to_string(),
            resize_down: "C-Down".to_string(),
            zoom: "z".to_string(),
            next_window: "n".to_string(),
            prev_window: "p".to_string(),
            copy_mode: "[".to_string(),
            rename_window: ",".to_string(),
            rename_session: "$".to_string(),
        }
    }
}

impl Config {
    pub fn scrollback_lines(&self) -> usize {
        self.general.scrollback_lines
    }

    pub fn ring_bytes(&self) -> usize {
        self.holder.ring_bytes
    }

    pub fn shell(&self) -> Option<&str> {
        self.general.shell.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let config = Config::default();
        assert_eq!(config.general.prefix, "C-b");
        assert_eq!(config.general.scrollback_lines, 10_000);
        assert_eq!(config.holder.ring_bytes, 4 * 1024 * 1024);
        assert!(config.status.enabled);
        assert_eq!(config.keybinds.split_vertical, "%");
        assert_eq!(config.keybinds.split_horizontal, "\"");
    }

    #[test]
    fn partial_toml_falls_back_to_defaults() {
        let config: Config = toml::from_str("[general]\nscrollback_lines = 500\n").unwrap();
        assert_eq!(config.general.scrollback_lines, 500);
        assert_eq!(config.general.prefix, "C-b");
        assert_eq!(config.keybinds.detach, "d");
    }

    #[test]
    fn unknown_field_is_rejected() {
        let result: Result<Config, _> = toml::from_str("[general]\nnope = 1\n");
        assert!(result.is_err());
    }
}
