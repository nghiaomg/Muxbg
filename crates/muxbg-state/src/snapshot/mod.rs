use muxbg_layout::Layout;
use muxbg_proto::geometry::Size;
use muxbg_proto::ids::PaneId;
use serde::{Deserialize, Serialize};

pub const STATE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedState {
    pub version: u32,
    pub sessions: Vec<SessionSnapshot>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            sessions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionSnapshot {
    pub id: u64,
    pub name: String,
    pub size: Size,
    pub windows: Vec<WindowSnapshot>,
    pub active_window: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSnapshot {
    pub id: u64,
    pub name: String,
    pub layout: Layout,
    pub panes: Vec<PaneSnapshot>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneSnapshot {
    pub id: PaneId,
    pub socket: String,
    pub cols: u16,
    pub rows: u16,
    pub cwd: String,
    pub title: String,
}

impl PersistedState {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn is_current(&self) -> bool {
        self.version == STATE_VERSION
    }

    pub fn pane_count(&self) -> usize {
        self.sessions
            .iter()
            .flat_map(|session| &session.windows)
            .map(|window| window.panes.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use muxbg_layout::{Layout, SplitDir};

    fn sample() -> PersistedState {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        PersistedState {
            version: STATE_VERSION,
            sessions: vec![SessionSnapshot {
                id: 1,
                name: "main".into(),
                size: Size::new(80, 24),
                windows: vec![WindowSnapshot {
                    id: 1,
                    name: "shell".into(),
                    layout,
                    panes: vec![
                        PaneSnapshot {
                            id: PaneId(1),
                            socket: "/tmp/1.sock".into(),
                            cols: 39,
                            rows: 23,
                            cwd: "/home/user".into(),
                            title: "zsh".into(),
                        },
                        PaneSnapshot {
                            id: PaneId(2),
                            socket: "/tmp/2.sock".into(),
                            cols: 40,
                            rows: 23,
                            cwd: "/home/user".into(),
                            title: "vim".into(),
                        },
                    ],
                }],
                active_window: 0,
            }],
        }
    }

    #[test]
    fn toml_roundtrip() {
        let state = sample();
        let text = toml::to_string(&state).unwrap();
        let parsed: PersistedState = toml::from_str(&text).unwrap();
        assert_eq!(parsed, state);
    }

    #[test]
    fn postcard_roundtrip() {
        let state = sample();
        let bytes = postcard::to_allocvec(&state).unwrap();
        let parsed: PersistedState = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(parsed, state);
    }

    #[test]
    fn pane_count_walks_tree() {
        assert_eq!(sample().pane_count(), 2);
    }

    #[test]
    fn default_state_is_current() {
        assert!(PersistedState::default().is_current());
    }
}
