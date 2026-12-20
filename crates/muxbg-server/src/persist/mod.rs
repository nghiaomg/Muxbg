use std::collections::HashMap;

use muxbg_proto::ids::SessionId;
use muxbg_state::{PaneSnapshot, PersistedState, SessionSnapshot, WindowSnapshot, STATE_VERSION};

use crate::session::Session;

pub fn snapshot(sessions: &HashMap<SessionId, Session>) -> PersistedState {
    let mut ordered: Vec<&Session> = sessions.values().collect();
    ordered.sort_by_key(|session| session.id);
    PersistedState {
        version: STATE_VERSION,
        sessions: ordered.into_iter().map(session_snapshot).collect(),
    }
}

pub fn session_snapshot(session: &Session) -> SessionSnapshot {
    SessionSnapshot {
        id: session.id.0,
        name: session.name.clone(),
        size: session.size,
        active_window: session.active_window,
        windows: session
            .windows
            .iter()
            .map(|window| {
                let mut panes: Vec<PaneSnapshot> = window
                    .panes
                    .values()
                    .map(|pane| PaneSnapshot {
                        id: pane.id,
                        socket: pane.socket.to_string_lossy().into_owned(),
                        cols: pane.size.cols,
                        rows: pane.size.rows,
                        cwd: pane.cwd.to_string_lossy().into_owned(),
                        title: pane.title.clone(),
                    })
                    .collect();
                panes.sort_by_key(|pane| pane.id);
                WindowSnapshot {
                    id: window.id.0,
                    name: window.name.clone(),
                    layout: window.layout.clone(),
                    panes,
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane::tests::pane;
    use crate::window::Window;
    use muxbg_proto::geometry::Size;
    use muxbg_proto::ids::{PaneId, WindowId};

    fn sessions() -> HashMap<SessionId, Session> {
        let mut map = HashMap::new();
        let mut window = Window::new(WindowId(1), "shell".into(), pane(1, 80, 23));
        window.split(PaneId(1), pane(2, 40, 23), muxbg_layout::SplitDir::Columns);
        map.insert(
            SessionId(1),
            Session::new(SessionId(1), "main".into(), Size::new(80, 24), window),
        );
        map.insert(
            SessionId(2),
            Session::new(
                SessionId(2),
                "second".into(),
                Size::new(90, 30),
                Window::new(WindowId(2), "shell".into(), pane(3, 90, 29)),
            ),
        );
        map
    }

    #[test]
    fn snapshot_contains_all_sessions_sorted() {
        let state = snapshot(&sessions());
        assert_eq!(state.sessions.len(), 2);
        assert_eq!(state.sessions[0].id, 1);
        assert_eq!(state.sessions[1].id, 2);
        assert_eq!(state.pane_count(), 3);
    }

    #[test]
    fn snapshot_keeps_layout_and_pane_sizes() {
        let state = snapshot(&sessions());
        let window = &state.sessions[0].windows[0];
        assert_eq!(window.layout.panes().len(), 2);
        assert_eq!(window.panes.len(), 2);
        let sizes: Vec<u16> = window.panes.iter().map(|pane| pane.cols).collect();
        assert_eq!(sizes, vec![80, 40]);
        assert_eq!(window.panes[0].rows, 23);
    }

    #[test]
    fn snapshot_roundtrips_through_toml() {
        let state = snapshot(&sessions());
        let text = toml::to_string(&state).unwrap();
        let parsed: PersistedState = toml::from_str(&text).unwrap();
        assert_eq!(parsed, state);
    }
}
