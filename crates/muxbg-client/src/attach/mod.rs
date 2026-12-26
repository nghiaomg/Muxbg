use std::path::Path;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyEventKind, MouseEventKind};
use crossterm::terminal;
use muxbg_config::KeyAction;
use muxbg_proto::client::{ClientMessage, Input, ServerMessage};
use muxbg_proto::geometry::Size;
use muxbg_proto::request::Request;
use muxbg_proto::response::{Response, SessionInfo};
use muxbg_proto::version::{ATTACH_REVISION, COPY_HISTORY, MOUSE_AND_CURSOR, PROTOCOL_VERSION};
use muxbg_proto::wire::tokio_wire::{read_frame, write_frame};
use muxbg_state::paths;
use tokio::net::UnixStream;
use tokio::sync::mpsc;

use crate::clipboard;
use crate::copy::{CopyOutcome, CopyState};
use crate::guard::TerminalGuard;
use crate::input::{action_command, to_key, to_mouse};
use crate::prompt::{Prompt, PromptKind, PromptOutcome};
use crate::render::{Overlay, Renderer};
use crate::settings::Settings;
use crate::welcome;
use crate::ClientOptions;

const SERVER_START_TIMEOUT: Duration = Duration::from_secs(5);

enum Outcome {
    Detached,
    SessionEnded,
    Disconnected,
    Rejected(String),
}

pub fn run(options: ClientOptions, guide: bool) -> anyhow::Result<()> {
    let settings = Settings::load(options.config_path.as_deref())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        if guide && options.session.is_none() {
            let socket = options.socket.clone().unwrap_or_else(paths::control_socket);
            if !has_sessions(&socket).await {
                welcome::print_welcome();
                return Ok(());
            }
        }
        let mut events = spawn_event_reader();
        let mut guard = TerminalGuard::new()?;
        let result = attach_loop(options, settings, &mut events).await;
        guard.restore()?;
        result
    })
}

async fn has_sessions(socket: &Path) -> bool {
    if let Some(sessions) = query_sessions(socket).await {
        return !sessions.is_empty();
    }
    !muxbg_state::StateStore::load(paths::state_file())
        .state()
        .sessions
        .is_empty()
}

async fn query_sessions(socket: &Path) -> Option<Vec<SessionInfo>> {
    let stream = UnixStream::connect(socket).await.ok()?;
    crate::check_server_owner(&stream).ok()?;
    let (mut reader, mut writer) = stream.into_split();
    write_frame(
        &mut writer,
        &ClientMessage::Hello {
            version: PROTOCOL_VERSION,
        },
    )
    .await
    .ok()?;
    write_frame(
        &mut writer,
        &ClientMessage::Request {
            request: Request::ListSessions,
        },
    )
    .await
    .ok()?;
    loop {
        match read_frame::<_, ServerMessage>(&mut reader).await.ok()? {
            ServerMessage::Response(Response::Sessions(sessions)) => return Some(sessions),
            ServerMessage::Error { .. } => return None,
            _ => continue,
        }
    }
}

/// `style` is a DECSCUSR number, 0 restoring the terminal's own shape.
fn set_cursor_style(style: u8) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    write!(out, "\x1b[{} q", style.min(6))?;
    out.flush()
}

fn spawn_event_reader() -> mpsc::UnboundedReceiver<Event> {
    let (sender, receiver) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        while let Ok(event) = crossterm::event::read() {
            if sender.send(event).is_err() {
                break;
            }
        }
    });
    receiver
}

async fn attach_loop(
    options: ClientOptions,
    mut settings: Settings,
    events: &mut mpsc::UnboundedReceiver<Event>,
) -> anyhow::Result<()> {
    let socket = options.socket.clone().unwrap_or_else(paths::control_socket);
    let mut session_name = options.session.clone();
    let mut start_deadline: Option<Instant> = None;
    loop {
        let stream = match UnixStream::connect(&socket).await {
            Ok(stream) => {
                crate::check_server_owner(&stream)?;
                start_deadline = None;
                stream
            }
            Err(_) => {
                match start_deadline {
                    None => {
                        spawn_server(&options).await;
                        start_deadline = Some(Instant::now() + SERVER_START_TIMEOUT);
                    }
                    Some(deadline) if Instant::now() >= deadline => {
                        anyhow::bail!(crate::server_start_error(&socket));
                    }
                    Some(_) => {}
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        match run_connection(stream, &mut session_name, &mut settings, events).await? {
            Outcome::Detached | Outcome::SessionEnded => return Ok(()),
            Outcome::Rejected(reason) => anyhow::bail!(reason),
            Outcome::Disconnected => {
                draw_banner("muxbg: disconnected, reconnecting... (q to quit)")?;
                if !wait_for_reconnect(&socket, events).await? {
                    return Ok(());
                }
            }
        }
    }
}

async fn wait_for_reconnect(
    socket: &Path,
    events: &mut mpsc::UnboundedReceiver<Event>,
) -> anyhow::Result<bool> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        tokio::select! {
            event = events.recv() => {
                match event {
                    Some(Event::Key(key)) if key.kind != KeyEventKind::Release => {
                        if matches!(key.code, crossterm::event::KeyCode::Char('q') | crossterm::event::KeyCode::Esc) {
                            return Ok(false);
                        }
                    }
                    Some(_) => {}
                    None => return Ok(false),
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(250)) => {
                if socket.exists() {
                    return Ok(true);
                }
                if Instant::now() >= deadline {
                    return Ok(false);
                }
            }
        }
    }
}

async fn spawn_server(options: &ClientOptions) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut command = tokio::process::Command::new(exe);
    command.arg("server");
    if let Some(path) = &options.config_path {
        command.arg("--config").arg(path);
    }
    if let Some(socket) = &options.socket {
        command.arg("--socket").arg(socket);
    }
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let _ = command.status().await;
}

async fn run_connection(
    stream: UnixStream,
    session_name: &mut Option<String>,
    settings: &mut Settings,
    events: &mut mpsc::UnboundedReceiver<Event>,
) -> anyhow::Result<Outcome> {
    let (cols, rows) = terminal::size()?;
    let size = Size::new(cols, rows);
    let (mut reader, mut writer) = stream.into_split();
    write_frame(
        &mut writer,
        &ClientMessage::Hello {
            version: PROTOCOL_VERSION,
        },
    )
    .await?;
    write_frame(
        &mut writer,
        &ClientMessage::Attach {
            session: session_name.clone(),
            size,
            cwd: std::env::current_dir()
                .ok()
                .map(|cwd| cwd.to_string_lossy().into_owned()),
        },
    )
    .await?;
    let (out_tx, mut out_rx) = mpsc::channel::<ClientMessage>(64);
    tokio::spawn(async move {
        while let Some(message) = out_rx.recv().await {
            if write_frame(&mut writer, &message).await.is_err() {
                break;
            }
        }
    });
    let (message_tx, mut message_rx) = mpsc::channel::<ServerMessage>(64);
    tokio::spawn(async move {
        while let Ok(message) = read_frame::<_, ServerMessage>(&mut reader).await {
            if message_tx.send(message).await.is_err() {
                break;
            }
        }
    });
    let mut renderer = Renderer::new(size);
    let mut last_render: Option<muxbg_proto::frame::Render> = None;
    let mut copy: Option<CopyState> = None;
    let mut prompt: Option<Prompt> = None;
    let mut prefix_pending = false;
    let mut message: Option<(String, Instant)> = None;
    let mut welcomed = false;
    let mut server_revision = 1;
    // A shape left by an earlier connection is no longer the server's.
    set_cursor_style(0)?;
    let mut ticker = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            event = events.recv() => {
                let Some(event) = event else {
                    return Ok(Outcome::Disconnected);
                };
                match event {
                    Event::Key(key_event) => {
                        if key_event.kind == KeyEventKind::Release {
                            continue;
                        }
                        let Some(key) = to_key(key_event) else {
                            continue;
                        };
                        if let Some(state) = copy.as_mut() {
                            let outcome = state.handle_key(key);
                            match outcome {
                                CopyOutcome::Continue => {
                                    if let Some(render) = &last_render {
                                        let mut out = std::io::stdout().lock();
                                        renderer.draw(&mut out, render, Overlay::Copy(state))?;
                                    }
                                }
                                CopyOutcome::Exit => {
                                    copy = None;
                                    let _ = out_tx.send(ClientMessage::Command { command: muxbg_proto::command::Command::Refresh }).await;
                                }
                                CopyOutcome::Yank(text) => {
                                    clipboard::write(&text)?;
                                    copy = None;
                                    let _ = out_tx.send(ClientMessage::Command { command: muxbg_proto::command::Command::Refresh }).await;
                                }
                            }
                            continue;
                        }
                        if let Some(state) = prompt.as_mut() {
                            match state.handle_key(key) {
                                PromptOutcome::Continue => {}
                                PromptOutcome::Cancel => prompt = None,
                                PromptOutcome::Submit(command) => {
                                    prompt = None;
                                    let _ = out_tx.send(ClientMessage::Command { command }).await;
                                }
                            }
                            if let Some(render) = &last_render {
                                let line = prompt.as_ref().map(Prompt::line);
                                let overlay = match &line {
                                    Some(line) => Overlay::Prompt(line),
                                    None => Overlay::None,
                                };
                                let mut out = std::io::stdout().lock();
                                renderer.draw(&mut out, render, overlay)?;
                            }
                            continue;
                        }
                        if key == settings.prefix {
                            if prefix_pending {
                                prefix_pending = false;
                                let _ = out_tx.send(ClientMessage::Input { input: Input::Key(key) }).await;
                            } else {
                                prefix_pending = true;
                            }
                            continue;
                        }
                        if prefix_pending {
                            prefix_pending = false;
                            match settings.keys.action_for(key) {
                                Some(KeyAction::Detach) => {
                                    let _ = out_tx.send(ClientMessage::Detach).await;
                                }
                                Some(KeyAction::CopyMode) => {
                                    if let Some(render) = &last_render {
                                        if let Some(state) = CopyState::new(render) {
                                            {
                                                let mut out = std::io::stdout().lock();
                                                renderer.draw(&mut out, render, Overlay::Copy(&state))?;
                                            }
                                            copy = Some(state);
                                            if server_revision >= COPY_HISTORY {
                                                let _ = out_tx.send(ClientMessage::CopyRequest).await;
                                            }
                                        }
                                    }
                                }
                                Some(action @ (KeyAction::RenameWindow | KeyAction::RenameSession)) => {
                                    let kind = if action == KeyAction::RenameWindow {
                                        PromptKind::RenameWindow
                                    } else {
                                        PromptKind::RenameSession
                                    };
                                    let state = Prompt::new(kind);
                                    if let Some(render) = &last_render {
                                        let mut out = std::io::stdout().lock();
                                        renderer.draw(&mut out, render, Overlay::Prompt(&state.line()))?;
                                    }
                                    prompt = Some(state);
                                }
                                Some(action) => {
                                    if let Some(command) = action_command(action) {
                                        let _ = out_tx.send(ClientMessage::Command { command }).await;
                                    }
                                }
                                None => {
                                    let _ = out_tx.send(ClientMessage::Input { input: Input::Key(key) }).await;
                                }
                            }
                            continue;
                        }
                        let _ = out_tx.send(ClientMessage::Input { input: Input::Key(key) }).await;
                    }
                    Event::Paste(text) => {
                        if let Some(state) = prompt.as_mut() {
                            state.insert(&text);
                            if let Some(render) = &last_render {
                                let mut out = std::io::stdout().lock();
                                renderer.draw(&mut out, render, Overlay::Prompt(&state.line()))?;
                            }
                            continue;
                        }
                        let _ = out_tx.send(ClientMessage::Input { input: Input::Paste(text) }).await;
                    }
                    Event::Resize(cols, rows) => {
                        copy = None;
                        let size = Size::new(cols, rows);
                        renderer.resize(size);
                        let _ = out_tx.send(ClientMessage::Resize { size }).await;
                    }
                    Event::Mouse(mouse) => {
                        if let Some(state) = copy.as_mut() {
                            let lines = match mouse.kind {
                                MouseEventKind::ScrollUp => -3,
                                MouseEventKind::ScrollDown => 3,
                                _ => continue,
                            };
                            state.scroll(lines);
                            if let Some(render) = &last_render {
                                let mut out = std::io::stdout().lock();
                                renderer.draw(&mut out, render, Overlay::Copy(state))?;
                            }
                            continue;
                        }
                        if prompt.is_some() {
                            continue;
                        }
                        let input = if server_revision >= MOUSE_AND_CURSOR {
                            Input::Mouse(to_mouse(mouse))
                        } else {
                            // A server from before mouse forwarding only scrolls.
                            let up = match mouse.kind {
                                MouseEventKind::ScrollUp => true,
                                MouseEventKind::ScrollDown => false,
                                _ => continue,
                            };
                            Input::Scroll { up, lines: 3 }
                        };
                        let _ = out_tx.send(ClientMessage::Input { input }).await;
                    }
                    _ => {}
                }
            }
            incoming = message_rx.recv() => {
                let Some(server_message) = incoming else {
                    return Ok(Outcome::Disconnected);
                };
                match server_message {
                    ServerMessage::Welcome { version, session } => {
                        welcomed = true;
                        server_revision = version;
                        if version >= MOUSE_AND_CURSOR {
                            let _ = out_tx.send(ClientMessage::Revision { revision: ATTACH_REVISION }).await;
                        }
                        *session_name = Some(session);
                    }
                    ServerMessage::Render(render) => {
                        if copy.is_none() {
                            last_render = Some(render.clone());
                            let line = prompt.as_ref().map(Prompt::line);
                            let overlay = match (&line, &message) {
                                (Some(line), _) => Overlay::Prompt(line),
                                (None, Some((text, _))) => Overlay::Message(text),
                                (None, None) => Overlay::None,
                            };
                            let mut out = std::io::stdout().lock();
                            renderer.draw(&mut out, &render, overlay)?;
                        }
                    }
                    ServerMessage::Error { message: text } => {
                        if !welcomed {
                            return Ok(Outcome::Rejected(text));
                        }
                        message = Some((text.clone(), Instant::now()));
                        if copy.is_none() {
                            if let Some(render) = &last_render {
                                let mut out = std::io::stdout().lock();
                                renderer.draw(&mut out, render, Overlay::Message(&text))?;
                            } else {
                                draw_banner(&text)?;
                            }
                        }
                    }
                    ServerMessage::CopyBuffer { pane, lines, top } => {
                        if let (Some(state), Some(render)) = (copy.as_mut(), &last_render) {
                            state.load(pane, lines, top as usize);
                            let mut out = std::io::stdout().lock();
                            renderer.draw(&mut out, render, Overlay::Copy(state))?;
                        }
                    }
                    ServerMessage::Response(_) => {}
                    ServerMessage::Detached => return Ok(Outcome::Detached),
                    ServerMessage::SessionEnded => return Ok(Outcome::SessionEnded),
                    ServerMessage::CursorStyle { style } => set_cursor_style(style)?,
                    ServerMessage::Bell => {
                        use std::io::Write;
                        let _ = std::io::stdout().write_all(b"\x07");
                    }
                    ServerMessage::Clipboard { data } => {
                        let _ = clipboard::write(&data);
                    }
                }
            }
            _ = ticker.tick() => {
                settings.reload_if_changed();
                if let Some((_, at)) = &message {
                    if at.elapsed() > Duration::from_secs(3) {
                        message = None;
                        if copy.is_none() {
                            if let Some(render) = &last_render {
                                let mut out = std::io::stdout().lock();
                                renderer.draw(&mut out, render, Overlay::None)?;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn draw_banner(text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let (cols, rows) = terminal::size()?;
    let mut out = std::io::stdout();
    write!(out, "\x1b[2J\x1b[1;1H")?;
    let x = cols.saturating_sub(text.chars().count() as u16) / 2;
    let y = rows / 2;
    write!(out, "\x1b[{};{}H\x1b[7m{}\x1b[0m", y + 1, x + 1, text)?;
    out.flush()
}
