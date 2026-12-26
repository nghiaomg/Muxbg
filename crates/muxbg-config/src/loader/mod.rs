use std::path::{Path, PathBuf};

use muxbg_proto::key::Key;

use crate::config::Config;
use crate::keybind::{build_table, parse_key, KeyTable};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid config: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("invalid prefix key {value:?}: {reason}")]
    Prefix { value: String, reason: String },
    #[error("invalid key binding {field} = {value:?}: {reason}")]
    Keybind {
        field: String,
        value: String,
        reason: String,
    },
}

pub fn default_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("muxbg")
        .join("config.toml")
}

pub fn parse(text: &str) -> Result<Config, ConfigError> {
    Ok(toml::from_str(text)?)
}

pub fn load(path: &Path) -> Result<Config, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    parse(&text)
}

pub fn load_or_default(path: Option<&Path>) -> Result<Config, ConfigError> {
    match path {
        Some(path) => load(path),
        None => {
            let path = default_path();
            if path.exists() {
                load(&path)
            } else {
                Ok(Config::default())
            }
        }
    }
}

pub fn resolve(config: &Config) -> Result<(Key, KeyTable), ConfigError> {
    let prefix = parse_key(&config.general.prefix).map_err(|reason| ConfigError::Prefix {
        value: config.general.prefix.clone(),
        reason,
    })?;
    let table = build_table(&config.keybinds).map_err(|errors| {
        let (field, value, reason) = errors.into_iter().next().unwrap();
        ConfigError::Keybind {
            field,
            value,
            reason,
        }
    })?;
    Ok((prefix, table))
}

#[cfg(test)]
mod tests {
    use super::*;
    use muxbg_proto::key::KeyCode;

    #[test]
    fn parses_full_config() {
        let text = r#"
[general]
prefix = "C-a"
scrollback_lines = 2000
shell = "/bin/zsh"

[holder]
ring_bytes = 1024

[status]
enabled = false
left = "L"
right = "R"

[keybinds]
detach = "Q"
zoom = "M-z"
"#;
        let config = parse(text).unwrap();
        assert_eq!(config.general.prefix, "C-a");
        assert_eq!(config.general.scrollback_lines, 2000);
        assert_eq!(config.general.shell.as_deref(), Some("/bin/zsh"));
        assert_eq!(config.holder.ring_bytes, 1024);
        assert!(!config.status.enabled);
        assert_eq!(config.keybinds.detach, "Q");
        assert_eq!(config.keybinds.zoom, "M-z");
    }

    #[test]
    fn resolves_prefix_and_binds() {
        let config = Config::default();
        let (prefix, table) = resolve(&config).unwrap();
        assert_eq!(prefix.code, KeyCode::Char('b'));
        // 17 configurable actions plus the ten window digits.
        assert_eq!(table.entries().len(), 29);
    }

    #[test]
    fn invalid_prefix_is_reported() {
        let mut config = Config::default();
        config.general.prefix = "Nope".to_string();
        assert!(matches!(resolve(&config), Err(ConfigError::Prefix { .. })));
    }

    #[test]
    fn invalid_bind_is_reported() {
        let mut config = Config::default();
        config.keybinds.zoom = "Nope".to_string();
        assert!(matches!(resolve(&config), Err(ConfigError::Keybind { .. })));
    }

    #[test]
    fn missing_explicit_file_is_an_error() {
        let path = std::env::temp_dir().join("muxbg-definitely-missing.toml");
        assert!(matches!(load(&path), Err(ConfigError::Read { .. })));
    }

    #[test]
    fn missing_default_file_uses_defaults() {
        let config = load_or_default(None).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn loads_from_disk() {
        let dir = std::env::temp_dir().join(format!("muxbg-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[general]\nscrollback_lines = 77\n").unwrap();
        let config = load(&path).unwrap();
        assert_eq!(config.general.scrollback_lines, 77);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn example_config_is_valid() {
        let config = parse(include_str!("../../../../config/config.example.toml")).unwrap();
        resolve(&config).unwrap();
        assert_eq!(config.general.prefix, "C-b");
        assert_eq!(config.keybinds.copy_mode, "[");
    }
}
