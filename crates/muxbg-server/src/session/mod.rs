use std::time::{Duration, Instant};

use muxbg_proto::geometry::{Rect, Size};
use muxbg_proto::ids::{ClientId, PaneId, SessionId};

use crate::window::Window;

/// Longest a frame waits for a program to finish its update.
pub const SYNC_HOLD: Duration = Duration::from_millis(150);

pub struct Session {
    pub id: SessionId,
    pub name: String,
    pub windows: Vec<Window>,
    pub active_window: usize,
    pub size: Size,
    pub clients: Vec<ClientId>,
    pub(crate) held_since: Option<Instant>,
}

impl Session {
    pub fn new(id: SessionId, name: String, size: Size, window: Window) -> Self {
        Self {
            id,
            name,
            windows: vec![window],
            active_window: 0,
            size,
            clients: Vec::new(),
            held_since: None,
        }
    }

    /// Whether to delay the frame because a visible pane is mid-update.
    pub fn hold_frame(&mut self, now: Instant) -> bool {
        let updating = self
            .window()
            .is_some_and(|window| window.panes.values().any(|pane| pane.term.synchronized()));
        let since = *self.held_since.get_or_insert(now);
        let hold = updating && now.duration_since(since) < SYNC_HOLD;
        if !hold {
            self.held_since = None;
        }
        hold
    }

    pub fn window(&self) -> Option<&Window> {
        self.windows.get(self.active_window)
    }

    pub fn window_mut(&mut self) -> Option<&mut Window> {
        self.windows.get_mut(self.active_window)
    }

    pub fn active_pane(&self) -> Option<PaneId> {
        self.window().and_then(|window| window.active_pane())
    }

    pub fn add_window(&mut self, window: Window) {
        self.windows.push(window);
        self.active_window = self.windows.len() - 1;
    }

    pub fn select_window(&mut self, index: usize) -> bool {
        if index < self.windows.len() {
            self.active_window = index;
            true
        } else {
            false
        }
    }

    pub fn next_window(&mut self, forward: bool) {
        if self.windows.is_empty() {
            return;
        }
        let len = self.windows.len();
        self.active_window = if forward {
            (self.active_window + 1) % len
        } else {
            (self.active_window + len - 1) % len
        };
    }

    pub fn content_area(&self, status_height: u16) -> Rect {
        Rect::new(
            0,
            0,
            self.size.cols,
            self.size.rows.saturating_sub(status_height),
        )
    }

    pub fn panes(&self) -> Vec<PaneId> {
        self.windows
            .iter()
            .flat_map(|window| window.panes.keys().copied())
            .collect()
    }

    pub fn pane(&self, id: PaneId) -> Option<&crate::pane::Pane> {
        self.windows.iter().find_map(|window| window.pane(id))
    }

    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut crate::pane::Pane> {
        self.windows
            .iter_mut()
            .find_map(|window| window.pane_mut(id))
    }
}

pub fn resolve_session_name(
    existing: &[String],
    requested: Option<String>,
) -> Result<String, String> {
    match requested {
        Some(name) => {
            if name.trim().is_empty() {
                return Err("session name must not be empty".to_string());
            }
            if existing.iter().any(|candidate| candidate == &name) {
                return Err(format!("session {name} already exists"));
            }
            Ok(name)
        }
        None => {
            if !existing.iter().any(|candidate| candidate == "main") {
                return Ok("main".to_string());
            }
            let mut index = 1u64;
            loop {
                let candidate = index.to_string();
                if !existing.iter().any(|name| name == &candidate) {
                    return Ok(candidate);
                }
                index += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane::tests::pane;
    use crate::window::Window;
    use muxbg_proto::ids::WindowId;

    fn session() -> Session {
        Session::new(
            SessionId(1),
            "main".into(),
            Size::new(80, 24),
            Window::new(WindowId(1), "shell".into(), pane(1, 80, 23)),
        )
    }

    #[test]
    fn content_area_reserves_status_row() {
        let session = session();
        assert_eq!(session.content_area(0), Rect::new(0, 0, 80, 24));
        assert_eq!(session.content_area(1), Rect::new(0, 0, 80, 23));
    }

    #[test]
    fn frame_waits_for_a_synchronized_update_but_not_forever() {
        let mut session = session();
        let start = Instant::now();
        assert!(!session.hold_frame(start));
        let pane = session.window_mut().unwrap().pane_mut(PaneId(1)).unwrap();
        pane.term.advance(b"\x1b[?2026h");
        assert!(session.hold_frame(start));
        assert!(session.hold_frame(start + SYNC_HOLD / 2));
        assert!(!session.hold_frame(start + SYNC_HOLD));
    }

    #[test]
    fn windows_cycle() {
        let mut session = session();
        session.add_window(Window::new(WindowId(2), "two".into(), pane(2, 80, 23)));
        assert_eq!(session.active_window, 1);
        session.next_window(true);
        assert_eq!(session.active_window, 0);
        session.next_window(false);
        assert_eq!(session.active_window, 1);
    }

    #[test]
    fn selects_window_in_range() {
        let mut session = session();
        assert!(session.select_window(0));
        assert!(!session.select_window(3));
    }

    #[test]
    fn finds_panes_across_windows() {
        let mut session = session();
        session.add_window(Window::new(WindowId(2), "two".into(), pane(2, 80, 23)));
        assert!(session.pane(PaneId(1)).is_some());
        assert!(session.pane(PaneId(2)).is_some());
        assert!(session.pane(PaneId(3)).is_none());
        assert_eq!(session.panes().len(), 2);
    }

    #[test]
    fn names_new_session_main_when_free() {
        assert_eq!(resolve_session_name(&[], None).unwrap(), "main");
        assert_eq!(
            resolve_session_name(&["work".to_string()], None).unwrap(),
            "main"
        );
    }

    #[test]
    fn names_new_session_numerically_when_main_exists() {
        let existing = vec!["main".to_string()];
        assert_eq!(resolve_session_name(&existing, None).unwrap(), "1");
        let existing = vec!["main".to_string(), "1".to_string(), "2".to_string()];
        assert_eq!(resolve_session_name(&existing, None).unwrap(), "3");
    }

    #[test]
    fn requested_name_must_be_unique_and_non_empty() {
        let existing = vec!["main".to_string()];
        assert_eq!(
            resolve_session_name(&existing, Some("ec".into())).unwrap(),
            "ec"
        );
        assert!(resolve_session_name(&existing, Some("main".into())).is_err());
        assert!(resolve_session_name(&existing, Some("  ".into())).is_err());
    }
}
