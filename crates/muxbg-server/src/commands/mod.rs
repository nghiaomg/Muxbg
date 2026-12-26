use muxbg_layout::{focus, SplitDir};
use muxbg_proto::client::ServerMessage;
use muxbg_proto::command::{Command, SplitAxis};
use muxbg_proto::geometry::Size;
use muxbg_proto::ids::{ClientId, PaneId, SessionId, WindowId};
use muxbg_proto::version::ATTACH_REVISION;

use crate::runtime::Server;
use crate::window::Window;

impl Server {
    pub(crate) async fn handle_command(&mut self, id: ClientId, command: Command) {
        let Some(session_id) = self.clients.get(&id).and_then(|client| client.session) else {
            return;
        };
        match command {
            Command::Detach => self.detach_client(id),
            Command::SplitPane { axis } => self.split_pane(session_id, axis).await,
            Command::ClosePane => {
                if let Some(pane) = self
                    .sessions
                    .get(&session_id)
                    .and_then(|session| session.active_pane())
                {
                    self.remove_pane(pane, true).await;
                }
            }
            Command::Focus { dir } => {
                let area = self
                    .sessions
                    .get(&session_id)
                    .map(|session| {
                        session
                            .content_area(crate::render::status_height(&self.config, session.size))
                    })
                    .unwrap_or_default();
                if let Some(window) = self
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|session| session.window_mut())
                {
                    focus::move_focus(&mut window.layout, dir, area);
                }
                self.touch();
            }
            Command::ResizePane { dir, amount } => {
                let area = self
                    .sessions
                    .get(&session_id)
                    .map(|session| {
                        session
                            .content_area(crate::render::status_height(&self.config, session.size))
                    })
                    .unwrap_or_default();
                if let Some(window) = self
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|session| session.window_mut())
                {
                    muxbg_layout::resize::resize_active(&mut window.layout, dir, amount, area);
                }
                self.resize_session(session_id).await;
            }
            Command::Zoom => {
                let area = self
                    .sessions
                    .get(&session_id)
                    .map(|session| {
                        session
                            .content_area(crate::render::status_height(&self.config, session.size))
                    })
                    .unwrap_or_default();
                if let Some(window) = self
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|session| session.window_mut())
                {
                    if let Some(active) = window.layout.active() {
                        window.layout.zoom(active);
                    }
                }
                let _ = area;
                self.resize_session(session_id).await;
            }
            Command::NewWindow => self.new_window(session_id).await,
            Command::NextWindow { forward } => {
                if let Some(session) = self.sessions.get_mut(&session_id) {
                    session.next_window(forward);
                }
                self.resize_session(session_id).await;
                self.touch();
            }
            Command::SelectWindow { index } => {
                if let Some(session) = self.sessions.get_mut(&session_id) {
                    session.select_window(index as usize);
                }
                self.resize_session(session_id).await;
                self.touch();
            }
            Command::RenameSession { name } => {
                // Sessions are attached and killed by name, so names stay unique.
                let taken = self
                    .sessions
                    .values()
                    .any(|session| session.id != session_id && session.name == name);
                if taken {
                    self.send_to_client(
                        id,
                        ServerMessage::Error {
                            message: format!("a session named {name} already exists"),
                        },
                    );
                } else {
                    self.rename_session(session_id, name);
                }
                self.save_now();
            }
            Command::RenameWindow { name } => {
                if let Some(window) = self
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|session| session.window_mut())
                {
                    window.name = name;
                }
                self.save_now();
            }
            Command::Scroll { delta } => {
                if let Some(pane_id) = self
                    .sessions
                    .get(&session_id)
                    .and_then(|session| session.active_pane())
                {
                    if let Some(pane) = self.pane_mut(pane_id) {
                        pane.term.scroll(delta);
                    }
                }
            }
            Command::Refresh => {}
        }
        self.dirty = true;
    }

    fn rename_session(&mut self, session_id: SessionId, name: String) {
        if let Some(session) = self.sessions.get_mut(&session_id) {
            session.name = name.clone();
        }
        // Clients reconnect by name, so they have to hear the new one.
        let attached = self
            .clients
            .values()
            .filter(|client| client.session == Some(session_id));
        for client in attached {
            client.send_critical(ServerMessage::Welcome {
                version: ATTACH_REVISION,
                session: name.clone(),
            });
        }
    }

    async fn split_pane(&mut self, session_id: SessionId, axis: SplitAxis) {
        let dir = match axis {
            SplitAxis::Columns => SplitDir::Columns,
            SplitAxis::Rows => SplitDir::Rows,
        };
        let Some((area, target, target_rect, cwd, layout)) =
            self.sessions.get(&session_id).and_then(|session| {
                let status_height = crate::render::status_height(&self.config, session.size);
                let area = session.content_area(status_height);
                let window = session.window()?;
                let target = window.active_pane()?;
                let target_rect = window.layout.rect_of(target, area)?.rect;
                let cwd = window
                    .pane(target)
                    .map(|pane| pane.working_dir())
                    .unwrap_or_default();
                Some((area, target, target_rect, cwd, window.layout.clone()))
            })
        else {
            return;
        };
        let axis_size = match dir {
            SplitDir::Columns => target_rect.cols,
            SplitDir::Rows => target_rect.rows,
        };
        if axis_size < 3 {
            self.error_to_session(session_id, "pane is too small to split".to_string());
            return;
        }
        let new_id = PaneId(self.next_pane);
        let mut preview = layout;
        preview.split(target, new_id, dir);
        let new_size = preview
            .rect_of(new_id, area)
            .map(|entry| entry.rect.size())
            .unwrap_or(Size::new(40, 20));
        match self.create_pane(new_size, cwd).await {
            Ok(pane) => {
                if let Some(window) = self
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|session| session.window_mut())
                {
                    window.split(target, pane, dir);
                }
                self.resize_session(session_id).await;
                self.save_now();
            }
            Err(error) => {
                self.error_to_session(session_id, format!("failed to create pane: {error}"));
            }
        }
    }

    async fn new_window(&mut self, session_id: SessionId) {
        let Some((size, cwd, count)) = self.sessions.get(&session_id).map(|session| {
            let status_height = crate::render::status_height(&self.config, session.size);
            let area = session.content_area(status_height);
            let cwd = session
                .active_pane()
                .and_then(|id| session.pane(id))
                .map(|pane| pane.working_dir())
                .unwrap_or_default();
            (area.size(), cwd, session.windows.len())
        }) else {
            return;
        };
        match self.create_pane(size, cwd).await {
            Ok(pane) => {
                let window = Window::new(WindowId(self.next_window), format!("{count}"), pane);
                self.next_window += 1;
                if let Some(session) = self.sessions.get_mut(&session_id) {
                    session.add_window(window);
                }
                self.resize_session(session_id).await;
                self.save_now();
            }
            Err(error) => {
                self.error_to_session(session_id, format!("failed to create window: {error}"));
            }
        }
    }

    pub(crate) async fn remove_pane(&mut self, pane_id: PaneId, shutdown: bool) {
        let Some(session_id) = self.session_of_pane(pane_id) else {
            return;
        };
        let link = if shutdown {
            self.pane(pane_id).map(|pane| pane.holder.clone())
        } else {
            None
        };
        let empty_session = {
            let Some(session) = self.sessions.get_mut(&session_id) else {
                return;
            };
            let mut window_index = None;
            let mut window_empty = false;
            for (index, window) in session.windows.iter_mut().enumerate() {
                if window.panes.contains_key(&pane_id) {
                    window_empty = window.close(pane_id);
                    window_index = Some(index);
                    break;
                }
            }
            if window_empty {
                if let Some(index) = window_index {
                    session.windows.remove(index);
                    if session.windows.is_empty() {
                        session.active_window = 0;
                    } else if index < session.active_window {
                        session.active_window -= 1;
                    } else if session.active_window >= session.windows.len() {
                        session.active_window = session.windows.len() - 1;
                    }
                }
            }
            session.windows.is_empty()
        };
        if empty_session {
            self.sessions.remove(&session_id);
            if self.default_session == Some(session_id) {
                self.default_session = self.sessions.values().next().map(|session| session.id);
            }
            self.end_session_clients(session_id);
        } else {
            self.resize_session(session_id).await;
        }
        if let Some(link) = link {
            link.shutdown().await;
        }
        self.save_now();
        self.dirty = true;
    }

    pub(crate) async fn kill_session(&mut self, session_id: SessionId) {
        let Some(session) = self.sessions.remove(&session_id) else {
            return;
        };
        let links: Vec<crate::holder::HolderLink> = session
            .windows
            .iter()
            .flat_map(|window| window.panes.values())
            .map(|pane| pane.holder.clone())
            .collect();
        for link in links {
            link.shutdown().await;
        }
        if self.default_session == Some(session_id) {
            self.default_session = self.sessions.values().next().map(|session| session.id);
        }
        self.end_session_clients(session_id);
        self.save_now();
        self.dirty = true;
    }

    pub(crate) fn error_to_session(&self, session_id: SessionId, message: String) {
        let Some(session) = self.sessions.get(&session_id) else {
            return;
        };
        for client_id in &session.clients {
            if let Some(client) = self.clients.get(client_id) {
                client.send_critical(muxbg_proto::client::ServerMessage::Error {
                    message: message.clone(),
                });
            }
        }
    }
}
