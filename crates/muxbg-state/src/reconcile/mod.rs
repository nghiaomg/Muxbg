use crate::snapshot::{PaneSnapshot, PersistedState};

#[derive(Debug)]
pub struct ReconcileOutcome {
    pub state: PersistedState,
    pub dropped: Vec<PaneSnapshot>,
}

pub fn reconcile(
    mut state: PersistedState,
    mut is_alive: impl FnMut(&PaneSnapshot) -> bool,
) -> ReconcileOutcome {
    let mut dropped = Vec::new();
    state.sessions.retain_mut(|session| {
        session.windows.retain_mut(|window| {
            window.panes.retain(|pane| {
                if is_alive(pane) {
                    true
                } else {
                    dropped.push(pane.clone());
                    false
                }
            });
            for pane in window.panes.iter().map(|pane| pane.id).collect::<Vec<_>>() {
                if !window.layout.contains(pane) {
                    window.layout.close(pane);
                }
            }
            for pane in window.layout.panes() {
                if !window.panes.iter().any(|entry| entry.id == pane) {
                    window.layout.close(pane);
                }
            }
            if window.layout.is_empty() {
                window.panes.clear();
            }
            !window.panes.is_empty()
        });
        if session.active_window >= session.windows.len() {
            session.active_window = session.windows.len().saturating_sub(1);
        }
        !session.windows.is_empty()
    });
    ReconcileOutcome { state, dropped }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{SessionSnapshot, WindowSnapshot};
    use muxbg_layout::{Layout, SplitDir};
    use muxbg_proto::ids::PaneId;

    fn pane(id: u64) -> PaneSnapshot {
        PaneSnapshot {
            id: PaneId(id),
            socket: format!("/tmp/{id}.sock"),
            cols: 80,
            rows: 24,
            cwd: "/".into(),
            title: String::new(),
        }
    }

    fn state_with_panes(ids: &[u64]) -> PersistedState {
        let mut layout = Layout::single(PaneId(ids[0]));
        for id in &ids[1..] {
            layout.split(layout.active().unwrap(), PaneId(*id), SplitDir::Columns);
        }
        PersistedState {
            version: 1,
            sessions: vec![SessionSnapshot {
                id: 1,
                name: "main".into(),
                size: Default::default(),
                windows: vec![WindowSnapshot {
                    id: 1,
                    name: "shell".into(),
                    layout,
                    panes: ids.iter().map(|id| pane(*id)).collect(),
                }],
                active_window: 0,
            }],
        }
    }

    #[test]
    fn keeps_live_panes() {
        let outcome = reconcile(state_with_panes(&[1, 2]), |_| true);
        assert_eq!(outcome.dropped.len(), 0);
        assert_eq!(outcome.state.pane_count(), 2);
    }

    #[test]
    fn drops_dead_panes_from_layout() {
        let outcome = reconcile(state_with_panes(&[1, 2, 3]), |pane| pane.id != PaneId(2));
        assert_eq!(outcome.dropped.len(), 1);
        assert_eq!(outcome.dropped[0].id, PaneId(2));
        let window = &outcome.state.sessions[0].windows[0];
        assert_eq!(window.panes.len(), 2);
        assert_eq!(window.layout.panes().len(), 2);
        assert!(!window.layout.contains(PaneId(2)));
    }

    #[test]
    fn removes_empty_windows_and_sessions() {
        let outcome = reconcile(state_with_panes(&[1]), |_| false);
        assert!(outcome.state.sessions.is_empty());
        assert_eq!(outcome.dropped.len(), 1);
    }

    #[test]
    fn clamps_active_window() {
        let mut state = state_with_panes(&[1]);
        state.sessions[0].active_window = 5;
        let outcome = reconcile(state, |_| true);
        assert_eq!(outcome.state.sessions[0].active_window, 0);
    }
}
