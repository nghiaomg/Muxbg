use muxbg_proto::client::{Input, ServerMessage};
use muxbg_proto::geometry::Size;
use muxbg_proto::ids::{ClientId, SessionId};
use muxbg_proto::request::Request;
use muxbg_proto::response::{Response, SessionInfo};
use muxbg_proto::version::PROTOCOL_VERSION;

use crate::input;
use crate::runtime::Server;

fn valid_size(size: Size) -> Option<Size> {
    if size.cols == 0 || size.rows == 0 {
        None
    } else {
        Some(size)
    }
}

impl Server {
    pub(crate) async fn attach_client(
        &mut self,
        id: ClientId,
        name: Option<String>,
        size: Size,
        cwd: Option<std::path::PathBuf>,
    ) {
        let Some(size) = valid_size(size) else {
            self.send_to_client(
                id,
                ServerMessage::Error {
                    message: "invalid terminal size".to_string(),
                },
            );
            return;
        };
        let session_id = match name {
            Some(name) => match self.sessions.values().find(|session| session.name == name) {
                Some(session) => session.id,
                None => {
                    self.send_to_client(
                        id,
                        ServerMessage::Error {
                            message: format!("no session named {name}"),
                        },
                    );
                    return;
                }
            },
            None => match self
                .default_session
                .filter(|session_id| self.sessions.contains_key(session_id))
                .or_else(|| self.sessions.values().next().map(|session| session.id))
            {
                Some(session_id) => session_id,
                None => {
                    let cwd = cwd
                        .or_else(|| std::env::current_dir().ok())
                        .unwrap_or_default();
                    match self.create_session("main".to_string(), cwd).await {
                        Ok(session_id) => session_id,
                        Err(error) => {
                            self.send_to_client(
                                id,
                                ServerMessage::Error {
                                    message: format!("failed to create session: {error}"),
                                },
                            );
                            return;
                        }
                    }
                }
            },
        };
        let previous_session = self.clients.get(&id).and_then(|client| client.session);
        if let Some(previous_session) = previous_session {
            if previous_session != session_id {
                if let Some(session) = self.sessions.get_mut(&previous_session) {
                    session.clients.retain(|client| *client != id);
                }
            }
        }
        if let Some(client) = self.clients.get_mut(&id) {
            client.session = Some(session_id);
            client.size = size;
            client.attached = true;
        }
        if let Some(session) = self.sessions.get_mut(&session_id) {
            if !session.clients.contains(&id) {
                session.clients.push(id);
            }
            session.size = size;
        }
        self.default_session = Some(session_id);
        let name = self
            .sessions
            .get(&session_id)
            .map(|session| session.name.clone())
            .unwrap_or_default();
        self.send_to_client(
            id,
            ServerMessage::Welcome {
                version: PROTOCOL_VERSION,
                session: name,
            },
        );
        self.resize_session(session_id).await;
        self.touch();
        self.dirty = true;
    }

    pub(crate) async fn resize_client(&mut self, id: ClientId, size: Size) {
        let Some(size) = valid_size(size) else {
            return;
        };
        let session_id = {
            let Some(client) = self.clients.get_mut(&id) else {
                return;
            };
            if client.size == size {
                return;
            }
            client.size = size;
            client.session
        };
        let Some(session_id) = session_id else {
            return;
        };
        if let Some(session) = self.sessions.get_mut(&session_id) {
            session.size = size;
        }
        self.resize_session(session_id).await;
        self.touch();
    }

    pub(crate) async fn handle_input(&mut self, id: ClientId, input: Input) {
        let Some(session_id) = self.clients.get(&id).and_then(|client| client.session) else {
            return;
        };
        let Some(pane_id) = self
            .sessions
            .get(&session_id)
            .and_then(|session| session.active_pane())
        else {
            return;
        };
        match input {
            Input::Scroll { up, lines } => {
                if let Some(pane) = self.pane_mut(pane_id) {
                    let delta = if up { lines as i32 } else { -(lines as i32) };
                    pane.term.scroll(delta);
                }
            }
            Input::Key(key) => {
                let Some((bytes, link)) = self.pane(pane_id).map(|pane| {
                    (
                        input::encode_key(key, pane.term.application_cursor()),
                        pane.holder.clone(),
                    )
                }) else {
                    return;
                };
                if let Some(pane) = self.pane_mut(pane_id) {
                    pane.term.scroll_to_bottom();
                }
                link.input(bytes).await;
            }
            Input::Paste(text) => {
                let Some((bytes, link)) = self.pane(pane_id).map(|pane| {
                    let mut bytes = Vec::new();
                    if pane.term.bracketed_paste() {
                        bytes.extend_from_slice(b"\x1b[200~");
                        bytes.extend_from_slice(text.as_bytes());
                        bytes.extend_from_slice(b"\x1b[201~");
                    } else {
                        bytes.extend_from_slice(text.as_bytes());
                    }
                    (bytes, pane.holder.clone())
                }) else {
                    return;
                };
                link.input(bytes).await;
            }
        }
        self.dirty = true;
    }

    pub(crate) fn detach_client(&mut self, id: ClientId) {
        let session_id = self.clients.get(&id).and_then(|client| client.session);
        if let Some(session_id) = session_id {
            if let Some(session) = self.sessions.get_mut(&session_id) {
                session.clients.retain(|client| *client != id);
            }
        }
        if let Some(client) = self.clients.get_mut(&id) {
            client.send_critical(ServerMessage::Detached);
            client.session = None;
            client.attached = false;
        }
    }

    pub(crate) fn remove_client(&mut self, id: ClientId) {
        if let Some(client) = self.clients.remove(&id) {
            if let Some(session_id) = client.session {
                if let Some(session) = self.sessions.get_mut(&session_id) {
                    session.clients.retain(|client| *client != id);
                }
            }
        }
    }

    pub(crate) fn end_session_clients(&mut self, session_id: muxbg_proto::ids::SessionId) {
        let client_ids: Vec<ClientId> = self
            .clients
            .values()
            .filter(|client| client.session == Some(session_id))
            .map(|client| client.id)
            .collect();
        for id in client_ids {
            if let Some(client) = self.clients.get_mut(&id) {
                client.send_critical(ServerMessage::SessionEnded);
                client.session = None;
                client.attached = false;
            }
        }
    }

    pub(crate) async fn serve_request(&mut self, request: Request) -> Response {
        match request {
            Request::ListSessions => {
                let mut sessions: Vec<SessionInfo> = self
                    .sessions
                    .values()
                    .map(|session| SessionInfo {
                        id: session.id.0,
                        name: session.name.clone(),
                        windows: session.windows.len() as u32,
                        panes: session
                            .windows
                            .iter()
                            .map(|window| window.panes.len() as u32)
                            .sum(),
                        attached: session.clients.len() as u32,
                    })
                    .collect();
                sessions.sort_by_key(|session| session.id);
                Response::Sessions(sessions)
            }
            Request::NewSession { name, cwd } => {
                let existing: Vec<String> = self
                    .sessions
                    .values()
                    .map(|session| session.name.clone())
                    .collect();
                let name = match crate::session::resolve_session_name(&existing, name) {
                    Ok(name) => name,
                    Err(message) => return Response::Error { message },
                };
                let cwd = cwd
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                match self.create_session(name.clone(), cwd).await {
                    Ok(_) => Response::SessionCreated { name },
                    Err(error) => Response::Error {
                        message: error.to_string(),
                    },
                }
            }
            Request::KillSession { name, id } => {
                let session_id = match (id, name) {
                    (Some(id), _) => self.sessions.get(&SessionId(id)).map(|session| session.id),
                    (None, Some(name)) => self
                        .sessions
                        .values()
                        .find(|session| session.name == name)
                        .map(|session| session.id),
                    (None, None) => self.default_session,
                };
                match session_id {
                    Some(session_id) => {
                        self.kill_session(session_id).await;
                        Response::Ok
                    }
                    None => Response::Error {
                        message: "no such session".to_string(),
                    },
                }
            }
            Request::HasSession { name } => {
                if self.sessions.values().any(|session| session.name == name) {
                    Response::Ok
                } else {
                    Response::Error {
                        message: "no such session".to_string(),
                    }
                }
            }
        }
    }
}
