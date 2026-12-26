use std::collections::HashMap;
use std::path::PathBuf;

use muxbg_proto::geometry::Size;
use muxbg_proto::ids::{PaneId, SessionId, WindowId};
use muxbg_state::reconcile;

use crate::holder;
use crate::pane::Pane;
use crate::runtime::Server;
use crate::session::Session;
use crate::window::Window;

impl Server {
    pub(crate) async fn restore(&mut self) {
        let persisted = self.state.state().clone();
        let outcome = reconcile(persisted, |pane| {
            std::path::Path::new(&pane.socket).exists()
        });
        for dropped in &outcome.dropped {
            tracing::warn!(
                pane = %dropped.id,
                socket = %dropped.socket,
                "dropping dead pane from saved state"
            );
        }
        let mut next_session = self.next_session;
        let mut next_window = self.next_window;
        let mut next_pane = self.next_pane;
        for session_snapshot in outcome.state.sessions {
            next_session = next_session.max(session_snapshot.id + 1);
            let mut windows = Vec::new();
            for window_snapshot in session_snapshot.windows {
                next_window = next_window.max(window_snapshot.id + 1);
                let mut panes = HashMap::new();
                for pane_snapshot in window_snapshot.panes {
                    next_pane = next_pane.max(pane_snapshot.id.0 + 1);
                    let size = Size::new(pane_snapshot.cols.max(1), pane_snapshot.rows.max(1));
                    let socket = PathBuf::from(&pane_snapshot.socket);
                    let link = match holder::unix::connect(
                        &socket,
                        pane_snapshot.id,
                        self.core_tx.clone(),
                    )
                    .await
                    {
                        Ok(link) => link,
                        Err(error) => {
                            tracing::warn!(
                                pane = %pane_snapshot.id,
                                %error,
                                "failed to reconnect to holder"
                            );
                            continue;
                        }
                    };
                    let _ = link.subscribe(0).await;
                    let mut pane = Pane::new(
                        pane_snapshot.id,
                        size,
                        link,
                        PathBuf::from(&pane_snapshot.cwd),
                        socket,
                        self.config.scrollback_lines(),
                    );
                    pane.title = pane_snapshot.title;
                    pane.replaying = true;
                    panes.insert(pane.id, pane);
                }
                if panes.is_empty() {
                    continue;
                }
                let mut layout = window_snapshot.layout;
                for pane_id in layout.panes() {
                    if !panes.contains_key(&pane_id) {
                        layout.close(pane_id);
                    }
                }
                if layout.is_empty() {
                    continue;
                }
                windows.push(Window {
                    id: WindowId(window_snapshot.id),
                    name: window_snapshot.name,
                    layout,
                    panes,
                });
            }
            if windows.is_empty() {
                continue;
            }
            let active_window = session_snapshot.active_window.min(windows.len() - 1);
            let session = Session {
                id: SessionId(session_snapshot.id),
                name: session_snapshot.name,
                windows,
                active_window,
                size: if session_snapshot.size.is_empty() {
                    Size::new(80, 24)
                } else {
                    session_snapshot.size
                },
                clients: Vec::new(),
                held_since: None,
            };
            if self.default_session.is_none() {
                self.default_session = Some(session.id);
            }
            self.sessions.insert(session.id, session);
        }
        self.next_session = next_session;
        self.next_window = next_window;
        self.next_pane = next_pane;
    }

    pub(crate) async fn create_session(
        &mut self,
        name: String,
        cwd: PathBuf,
    ) -> anyhow::Result<SessionId> {
        let id = SessionId(self.next_session);
        let size = Size::new(80, 24);
        let pane = self.create_pane(size, cwd).await?;
        let window = Window::new(WindowId(self.next_window), "shell".to_string(), pane);
        self.next_session += 1;
        self.next_window += 1;
        let session = Session::new(id, name, size, window);
        self.sessions.insert(id, session);
        if self.default_session.is_none() {
            self.default_session = Some(id);
        }
        self.resize_session(id).await;
        self.save_now();
        Ok(id)
    }

    pub(crate) async fn create_pane(&mut self, size: Size, cwd: PathBuf) -> anyhow::Result<Pane> {
        let id = PaneId(self.next_pane);
        self.next_pane += 1;
        let socket = muxbg_state::paths::holder_socket(id.0);
        let spec = self.shell_spec(&cwd);
        let log = muxbg_state::paths::log_dir().join(format!("holder-{}.log", id.0));
        let link = holder::unix::spawn(
            &self.holder_binary,
            &socket,
            &spec,
            size,
            self.config.ring_bytes(),
            &log,
            id,
            self.core_tx.clone(),
        )
        .await?;
        let _ = link.subscribe(0).await;
        Ok(Pane::new(
            id,
            size,
            link,
            cwd,
            socket,
            self.config.scrollback_lines(),
        ))
    }

    pub(crate) fn shell_spec(&self, cwd: &std::path::Path) -> muxbg_pty::CommandSpec {
        let spec = match self.config.shell() {
            Some(shell) => muxbg_pty::CommandSpec::new(shell),
            None => muxbg_pty::default_shell(),
        };
        spec.cwd(cwd)
    }
}
