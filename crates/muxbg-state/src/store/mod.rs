use std::path::{Path, PathBuf};

use crate::snapshot::{PersistedState, STATE_VERSION};

#[derive(Debug)]
pub struct StateStore {
    path: PathBuf,
    state: PersistedState,
}

impl StateStore {
    pub fn load(path: PathBuf) -> Self {
        let state = match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<PersistedState>(&text) {
                Ok(state) if state.version == STATE_VERSION => state,
                Ok(state) => {
                    tracing::warn!(
                        version = state.version,
                        expected = STATE_VERSION,
                        "ignoring state file with unsupported version"
                    );
                    PersistedState::default()
                }
                Err(error) => {
                    tracing::warn!(%error, "state file is corrupt, starting fresh");
                    let _ = std::fs::rename(&path, path.with_extension("toml.corrupt"));
                    PersistedState::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => PersistedState::default(),
            Err(error) => {
                tracing::warn!(%error, "failed to read state file, starting fresh");
                PersistedState::default()
            }
        };
        Self { path, state }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn state(&self) -> &PersistedState {
        &self.state
    }

    pub fn replace(&mut self, state: PersistedState) {
        self.state = state;
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string(&self.state).map_err(std::io::Error::other)?;
        let temporary = self.path.with_extension("toml.tmp");
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&temporary)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
        std::fs::rename(&temporary, &self.path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{SessionSnapshot, WindowSnapshot};
    use muxbg_layout::Layout;
    use muxbg_proto::geometry::Size;
    use muxbg_proto::ids::{PaneId, SessionId};

    fn sample_state() -> PersistedState {
        PersistedState {
            version: STATE_VERSION,
            sessions: vec![SessionSnapshot {
                id: SessionId(3).get(),
                name: "main".into(),
                size: Size::new(90, 30),
                windows: vec![WindowSnapshot {
                    id: 1,
                    name: "shell".into(),
                    layout: Layout::single(PaneId(9)),
                    panes: Vec::new(),
                }],
                active_window: 0,
            }],
        }
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.toml");
        let store = StateStore::load(path.clone());
        assert!(store.state().sessions.is_empty());
        let mut store = store;
        store.replace(sample_state());
        store.save().unwrap();
        let reloaded = StateStore::load(path);
        assert_eq!(reloaded.state(), &sample_state());
    }

    #[test]
    fn save_replaces_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.toml");
        let mut store = StateStore::load(path.clone());
        store.replace(sample_state());
        store.save().unwrap();
        store.replace(PersistedState::default());
        store.save().unwrap();
        let reloaded = StateStore::load(path);
        assert!(reloaded.state().sessions.is_empty());
    }

    #[test]
    fn corrupt_file_falls_back_to_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.toml");
        std::fs::write(&path, "not valid toml [[[").unwrap();
        let store = StateStore::load(path.clone());
        assert!(store.state().sessions.is_empty());
        assert!(path.with_extension("toml.corrupt").exists());
    }

    #[test]
    fn future_version_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.toml");
        std::fs::write(&path, "version = 999\nsessions = []\n").unwrap();
        let store = StateStore::load(path);
        assert!(store.state().sessions.is_empty());
    }
}
