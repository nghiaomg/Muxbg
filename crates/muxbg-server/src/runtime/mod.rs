use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use muxbg_config::Config;
use muxbg_proto::client::{ClientMessage, ServerMessage};
use muxbg_proto::geometry::Size;
use muxbg_proto::ids::{ClientId, PaneId, SessionId};
use muxbg_proto::version::MOUSE_AND_CURSOR;
use muxbg_state::{logging, paths, Saver, StateStore};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

use crate::client::ClientHandle;
use crate::events::CoreEvent;
use crate::options::ServerOptions;
use crate::session::Session;

pub const CORE_QUEUE: usize = 1024;

pub fn run(options: ServerOptions) -> anyhow::Result<()> {
    if !options.foreground {
        crate::daemon::daemonize()?;
    }
    paths::ensure_dirs()?;
    let _guard = logging::init_file("server", &paths::log_dir(), options.foreground)?;
    logging::install_panic_hook();
    let result = serve(options);
    if let Err(error) = &result {
        tracing::error!(error = %format!("{error:#}"), "server stopped with an error");
    }
    result
}

fn serve(options: ServerOptions) -> anyhow::Result<()> {
    let config = muxbg_config::load_or_default(options.config_path.as_deref())?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(run_async(options, config))
}

async fn run_async(options: ServerOptions, config: Config) -> anyhow::Result<()> {
    let socket_path = options.socket.clone().unwrap_or_else(paths::control_socket);
    let listener = bind_listener(&socket_path).await?;
    let (core_tx, core_rx) = mpsc::channel(CORE_QUEUE);
    let mut server = Server::new(config, core_tx.clone())?;
    server.restore().await;
    let accept = tokio::spawn(accept_loop(listener, core_tx));
    server.event_loop(core_rx).await;
    for client in server.clients.values() {
        client.send_critical(ServerMessage::Detached);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    accept.abort();
    let _ = std::fs::remove_file(&socket_path);
    server.save_now();
    Ok(())
}

async fn bind_listener(path: &Path) -> anyhow::Result<UnixListener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if path.exists() {
        match UnixStream::connect(path).await {
            Ok(_) => anyhow::bail!(
                "another muxbg server is already listening on {}",
                path.display()
            ),
            Err(_) => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    let listener = UnixListener::bind(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(listener)
}

async fn accept_loop(listener: UnixListener, core: mpsc::Sender<CoreEvent>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                if core
                    .send(CoreEvent::ClientAccepted { stream })
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Err(error) => {
                tracing::warn!(%error, "failed to accept client");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
}

async fn shutdown_signal(
    terminate: &mut Option<tokio::signal::unix::Signal>,
    interrupt: &mut Option<tokio::signal::unix::Signal>,
) {
    let term = async {
        match terminate {
            Some(signal) => {
                signal.recv().await;
            }
            None => std::future::pending::<()>().await,
        }
    };
    let intr = async {
        match interrupt {
            Some(signal) => {
                signal.recv().await;
            }
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = term => {},
        _ = intr => {},
    }
}

pub struct Server {
    pub(crate) config: Config,
    pub(crate) sessions: HashMap<SessionId, Session>,
    pub(crate) clients: HashMap<ClientId, ClientHandle>,
    pub(crate) next_session: u64,
    pub(crate) next_window: u64,
    pub(crate) next_pane: u64,
    pub(crate) next_client: u64,
    pub(crate) state: StateStore,
    pub(crate) saver: Saver,
    pub(crate) core_tx: mpsc::Sender<CoreEvent>,
    pub(crate) holder_binary: PathBuf,
    pub(crate) dirty: bool,
    pub(crate) default_session: Option<SessionId>,
}

impl Server {
    pub(crate) fn new(config: Config, core_tx: mpsc::Sender<CoreEvent>) -> anyhow::Result<Self> {
        Ok(Self {
            config,
            sessions: HashMap::new(),
            clients: HashMap::new(),
            next_session: 0,
            next_window: 1,
            next_pane: 1,
            next_client: 1,
            state: StateStore::load(paths::state_file()),
            saver: Saver::new(Duration::from_millis(500)),
            core_tx,
            holder_binary: holder_binary(),
            dirty: false,
            default_session: None,
        })
    }

    pub(crate) async fn event_loop(&mut self, mut rx: mpsc::Receiver<CoreEvent>) {
        let mut ticker = tokio::time::interval(Duration::from_millis(16));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
        let mut interrupt =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt()).ok();
        loop {
            tokio::select! {
                event = rx.recv() => {
                    match event {
                        Some(event) => self.handle(event).await,
                        None => break,
                    }
                }
                _ = ticker.tick() => self.on_tick(),
                _ = shutdown_signal(&mut terminate, &mut interrupt) => {
                    tracing::info!("shutdown requested");
                    break;
                }
            }
        }
    }

    async fn handle(&mut self, event: CoreEvent) {
        match event {
            CoreEvent::ClientAccepted { stream } => {
                self.add_client(stream);
            }
            CoreEvent::ClientMessage { id, message } => {
                self.handle_client_message(id, message).await;
            }
            CoreEvent::ClientGone { id } => self.remove_client(id),
            CoreEvent::HolderReady { pane, link } => {
                let target = self.pane_mut(pane).map(|pane| {
                    pane.holder = link.clone();
                    pane.disconnected = false;
                    (pane.last_seq, pane.size)
                });
                if let Some((from, size)) = target {
                    link.subscribe(from).await;
                    link.resize(size).await;
                }
            }
            CoreEvent::HolderOutput { pane, seq, data } => {
                self.feed_pane(pane, seq, &data).await;
            }
            CoreEvent::HolderReplayDone { pane, next_seq } => {
                tracing::debug!(pane = %pane, next_seq, "holder replay complete");
                let target = self.pane_mut(pane).map(|pane| {
                    pane.replaying = false;
                    (pane.holder.clone(), pane.size)
                });
                if let Some((link, size)) = target {
                    link.nudge().await;
                    link.resize(size).await;
                }
            }
            CoreEvent::HolderExited { pane, code } => {
                tracing::info!(pane = %pane, ?code, "pane exited");
                self.remove_pane(pane, false).await;
            }
            CoreEvent::HolderGone { pane } => self.holder_gone(pane),
            CoreEvent::HolderLost { pane } => {
                tracing::warn!(pane = %pane, "holder connection lost");
                if let Some(pane) = self.pane_mut(pane) {
                    pane.alive = false;
                    pane.disconnected = true;
                }
                self.dirty = true;
                self.touch();
            }
        }
    }

    fn holder_gone(&mut self, pane: PaneId) {
        let should_reconnect = match self.pane_mut(pane) {
            Some(pane) if pane.alive && !pane.disconnected => {
                pane.disconnected = true;
                true
            }
            _ => false,
        };
        if should_reconnect {
            tracing::warn!(pane = %pane, "holder connection dropped, reconnecting");
            let Some(socket) = self.pane(pane).map(|pane| pane.socket.clone()) else {
                return;
            };
            let core = self.core_tx.clone();
            tokio::spawn(async move {
                for _ in 0..20 {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    if !socket.exists() {
                        continue;
                    }
                    match crate::holder::unix::connect(&socket, pane, core.clone()).await {
                        Ok(link) => {
                            let _ = core.send(CoreEvent::HolderReady { pane, link }).await;
                            return;
                        }
                        Err(_) => continue,
                    }
                }
                let _ = core.send(CoreEvent::HolderLost { pane }).await;
            });
        }
    }

    fn on_tick(&mut self) {
        let stale = self
            .clients
            .values()
            .any(|client| client.attached && client.stale);
        if self.dirty || stale {
            self.render_clients();
        }
        if self.saver.take_due() {
            self.save_now();
        }
    }

    fn add_client(&mut self, stream: UnixStream) {
        let id = ClientId(self.next_client);
        self.next_client += 1;
        let out = crate::client::spawn(id, stream, self.core_tx.clone());
        self.clients.insert(
            id,
            ClientHandle {
                id,
                session: None,
                size: Size::new(80, 24),
                out,
                attached: false,
                revision: 1,
                mouse_grab: None,
                cursor_style: 0,
                stale: false,
            },
        );
    }

    async fn handle_client_message(&mut self, id: ClientId, message: ClientMessage) {
        match message {
            ClientMessage::Hello { version } => {
                if let Err(error) = muxbg_proto::version::check(version) {
                    self.send_to_client(
                        id,
                        ServerMessage::Error {
                            message: error.to_string(),
                        },
                    );
                }
            }
            ClientMessage::Request { request } => {
                let response = self.serve_request(request).await;
                self.send_to_client(id, ServerMessage::Response(response));
            }
            ClientMessage::Attach { session, size, cwd } => {
                self.attach_client(id, session, size, cwd.map(PathBuf::from))
                    .await;
            }
            ClientMessage::Resize { size } => self.resize_client(id, size).await,
            ClientMessage::Input { input } => self.handle_input(id, input).await,
            ClientMessage::Command { command } => self.handle_command(id, command).await,
            ClientMessage::Detach => self.detach_client(id),
            ClientMessage::CopyRequest => self.send_copy_buffer(id),
            ClientMessage::Revision { revision } => {
                if let Some(client) = self.clients.get_mut(&id) {
                    client.revision = revision;
                }
            }
        }
    }

    fn send_copy_buffer(&self, id: ClientId) {
        let Some(pane_id) = self
            .clients
            .get(&id)
            .and_then(|client| client.session)
            .and_then(|session| self.sessions.get(&session))
            .and_then(|session| session.active_pane())
        else {
            return;
        };
        if let Some(pane) = self.pane(pane_id) {
            let (lines, top) = pane.term.copy_lines();
            self.send_to_client(
                id,
                ServerMessage::CopyBuffer {
                    pane: pane_id,
                    lines,
                    top: top as u32,
                },
            );
        }
    }

    pub(crate) fn send_to_client(&self, id: ClientId, message: ServerMessage) {
        if let Some(client) = self.clients.get(&id) {
            client.send_critical(message);
        }
    }

    pub(crate) async fn feed_pane(&mut self, pane_id: PaneId, seq: u64, data: &[u8]) {
        let (events, link) = match self.pane_mut(pane_id) {
            Some(pane) => (pane.feed(seq, data), pane.holder.clone()),
            None => return,
        };
        for event in events {
            match event {
                muxbg_term::Event::Response(bytes) => {
                    link.input(bytes).await;
                }
                muxbg_term::Event::Bell => {
                    self.notify_pane_clients(pane_id, ServerMessage::Bell);
                }
                muxbg_term::Event::Clipboard(text) => {
                    self.notify_pane_clients(pane_id, ServerMessage::Clipboard { data: text });
                }
                muxbg_term::Event::Title(_) => {}
            }
        }
        self.dirty = true;
    }

    pub(crate) fn notify_pane_clients(&self, pane: PaneId, message: ServerMessage) {
        let Some(session_id) = self.session_of_pane(pane) else {
            return;
        };
        let Some(session) = self.sessions.get(&session_id) else {
            return;
        };
        for client_id in &session.clients {
            if let Some(client) = self.clients.get(client_id) {
                client.try_send(message.clone());
            }
        }
    }

    pub(crate) fn session_of_pane(&self, pane: PaneId) -> Option<SessionId> {
        self.sessions
            .values()
            .find(|session| {
                session
                    .windows
                    .iter()
                    .any(|window| window.panes.contains_key(&pane))
            })
            .map(|session| session.id)
    }

    pub(crate) fn pane(&self, id: PaneId) -> Option<&crate::pane::Pane> {
        self.sessions.values().find_map(|session| session.pane(id))
    }

    pub(crate) fn pane_mut(&mut self, id: PaneId) -> Option<&mut crate::pane::Pane> {
        self.sessions
            .values_mut()
            .find_map(|session| session.pane_mut(id))
    }

    /// Sends a frame to every client that is behind.
    pub(crate) fn render_clients(&mut self) {
        let now = std::time::Instant::now();
        let held: Vec<SessionId> = self
            .sessions
            .values_mut()
            .filter_map(|session| session.hold_frame(now).then_some(session.id))
            .collect();
        let dirty = self.dirty;
        let behind = self
            .clients
            .values_mut()
            .filter(|client| client.attached && (dirty || client.stale));
        for client in behind {
            let Some(session_id) = client.session else {
                continue;
            };
            if held.contains(&session_id) {
                continue;
            }
            let Some(session) = self.sessions.get(&session_id) else {
                continue;
            };
            if client.revision >= MOUSE_AND_CURSOR {
                let style = session
                    .active_pane()
                    .and_then(|pane| session.pane(pane))
                    .and_then(|pane| pane.term.cursor_style())
                    .map_or(0, |style| style.decscusr());
                if style != client.cursor_style
                    && client
                        .out
                        .try_send(ServerMessage::CursorStyle { style })
                        .is_ok()
                {
                    client.cursor_style = style;
                }
            }
            let config = &self.config;
            client.send_frame(|| {
                ServerMessage::Render(crate::render::render_session(session, config))
            });
        }
        // Stay dirty while a frame is held back.
        self.dirty = !held.is_empty();
    }

    pub(crate) async fn resize_session(&mut self, session_id: SessionId) {
        let Some(session) = self.sessions.get(&session_id) else {
            return;
        };
        let status_height = crate::render::status_height(&self.config, session.size);
        let area = session.content_area(status_height);
        let mut targets = Vec::new();
        for window in &session.windows {
            for (pane_id, size) in window.pane_sizes(area) {
                if let Some(pane) = window.panes.get(&pane_id) {
                    targets.push((pane_id, pane.holder.clone(), size));
                }
            }
        }
        for (pane_id, link, size) in targets {
            let changed = match self.pane_mut(pane_id) {
                Some(pane) => {
                    let changed = pane.size != size;
                    pane.resize(size);
                    changed
                }
                None => false,
            };
            if changed {
                link.resize(size).await;
            }
        }
        self.dirty = true;
    }

    pub(crate) fn touch(&mut self) {
        self.saver.touch();
    }

    pub(crate) fn save_now(&mut self) {
        let snapshot = crate::persist::snapshot(&self.sessions);
        self.state.replace(snapshot);
        if let Err(error) = self.state.save() {
            tracing::error!(%error, "failed to persist state");
        }
        self.saver.clear();
    }
}

fn holder_binary() -> PathBuf {
    if let Some(value) = std::env::var_os("MUXBG_HOLDER_BIN") {
        return PathBuf::from(value);
    }
    let name = if cfg!(windows) {
        "muxbg-holder.exe"
    } else {
        "muxbg-holder"
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(name);
            if candidate.exists() {
                return candidate;
            }
        }
    }
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holder_binary_resolution_prefers_env() {
        let previous = std::env::var_os("MUXBG_HOLDER_BIN");
        std::env::set_var("MUXBG_HOLDER_BIN", "/custom/holder");
        assert_eq!(holder_binary(), PathBuf::from("/custom/holder"));
        match previous {
            Some(value) => std::env::set_var("MUXBG_HOLDER_BIN", value),
            None => std::env::remove_var("MUXBG_HOLDER_BIN"),
        }
    }
}
