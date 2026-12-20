use std::path::{Path, PathBuf};
use std::time::SystemTime;

use muxbg_config::{default_path, load, resolve, Config, KeyTable};
use muxbg_proto::key::Key;

pub struct Settings {
    pub config: Config,
    pub prefix: Key,
    pub keys: KeyTable,
    pub path: Option<PathBuf>,
    pub modified: Option<SystemTime>,
}

impl Settings {
    pub fn load(config_path: Option<&Path>) -> anyhow::Result<Self> {
        let path = match config_path {
            Some(path) => Some(path.to_path_buf()),
            None => {
                let path = default_path();
                if path.exists() {
                    Some(path)
                } else {
                    None
                }
            }
        };
        let config = match &path {
            Some(path) => load(path)?,
            None => Config::default(),
        };
        let (prefix, keys) = resolve(&config)?;
        let modified = path.as_deref().and_then(modified);
        Ok(Self {
            config,
            prefix,
            keys,
            path,
            modified,
        })
    }

    pub fn reload_if_changed(&mut self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        let current = modified(path);
        if current == self.modified {
            return false;
        }
        let reloaded = load(path)
            .and_then(|config| resolve(&config).map(|(prefix, keys)| (config, prefix, keys)));
        match reloaded {
            Ok((config, prefix, keys)) => {
                self.config = config;
                self.prefix = prefix;
                self.keys = keys;
                self.modified = current;
                true
            }
            Err(_) => {
                self.modified = current;
                false
            }
        }
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_without_file() {
        let settings = Settings::load(None).unwrap();
        assert_eq!(settings.prefix.code, muxbg_proto::key::KeyCode::Char('b'));
        assert!(
            settings.path.is_none() || settings.path.as_deref().is_some_and(|path| path.exists())
        );
    }

    #[test]
    fn loads_explicit_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[general]\nprefix = \"C-a\"\n").unwrap();
        let settings = Settings::load(Some(&path)).unwrap();
        assert_eq!(settings.prefix.code, muxbg_proto::key::KeyCode::Char('a'));
        assert_eq!(settings.path.as_deref(), Some(path.as_path()));
    }

    #[test]
    fn reloads_after_modification() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[general]\nprefix = \"C-a\"\n").unwrap();
        let mut settings = Settings::load(Some(&path)).unwrap();
        assert!(!settings.reload_if_changed());
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "[general]\nprefix = \"C-x\"\n").unwrap();
        assert!(settings.reload_if_changed());
        assert_eq!(settings.prefix.code, muxbg_proto::key::KeyCode::Char('x'));
    }

    #[test]
    fn invalid_reload_keeps_previous_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[general]\nprefix = \"C-a\"\n").unwrap();
        let mut settings = Settings::load(Some(&path)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "[general]\nprefix = \"Nope\"\n").unwrap();
        assert!(!settings.reload_if_changed());
        assert_eq!(settings.prefix.code, muxbg_proto::key::KeyCode::Char('a'));
    }
}
