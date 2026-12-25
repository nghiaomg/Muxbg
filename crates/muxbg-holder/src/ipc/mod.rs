use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use muxbg_proto::holder::{HolderToServer, ServerToHolder};
use muxbg_proto::version::{check, PROTOCOL_VERSION};
use muxbg_proto::wire::{read_frame, write_frame};
use muxbg_pty::pty::MasterPty;
use muxbg_pty::size::pty_size;

use crate::child;
use crate::hub::{Hub, SubscriberId};

const SUBSCRIBER_QUEUE: usize = 512;

#[derive(Clone)]
pub struct Context {
    pub hub: Arc<Hub>,
    pub master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    pub writer: Arc<Mutex<Box<dyn Write + Send>>>,
    pub group_leader: Option<u32>,
    pub shutdown: Arc<AtomicBool>,
    pub exited: Arc<AtomicBool>,
}

pub fn bind(path: &Path) -> anyhow::Result<UnixListener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

pub fn accept_loop(
    listener: UnixListener,
    context: Context,
    exited: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    linger: Duration,
) {
    let mut exit_seen: Option<Instant> = None;
    loop {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        if exited.load(Ordering::SeqCst) {
            let started = *exit_seen.get_or_insert_with(Instant::now);
            if started.elapsed() >= linger {
                break;
            }
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let context = context.clone();
                thread::spawn(move || handle(stream, context));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::Interrupted
                        | std::io::ErrorKind::ConnectionAborted
                        | std::io::ErrorKind::ConnectionReset
                ) =>
            {
                thread::sleep(Duration::from_millis(25));
            }
            Err(error) => {
                tracing::error!(%error, "holder accept failed");
                break;
            }
        }
    }
    if shutdown.load(Ordering::SeqCst) {
        child::terminate(context.group_leader, context.exited.clone());
        let deadline = Instant::now() + Duration::from_millis(500);
        while !context.exited.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        if !context.exited.load(Ordering::SeqCst) {
            child::signal_group(context.group_leader, libc::SIGKILL);
        }
    }
}

/// Signals whatever owns the terminal now, such as an editor, not only the shell.
fn nudge_foreground(context: &Context) {
    let foreground = context
        .master
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .process_group_leader()
        .map(|pid| pid as u32);
    child::nudge(foreground.or(context.group_leader));
}

fn handle(stream: UnixStream, context: Context) {
    let Ok(mut reader) = stream.try_clone() else {
        return;
    };
    let Ok(ServerToHolder::Hello { version }) = read_frame::<_, ServerToHolder>(&mut reader) else {
        return;
    };
    let mut writer_stream = stream;
    let _ = write_frame(
        &mut writer_stream,
        &HolderToServer::Hello {
            version: PROTOCOL_VERSION,
        },
    );
    if check(version).is_err() {
        return;
    }
    let (sender, receiver) = sync_channel::<HolderToServer>(SUBSCRIBER_QUEUE);
    thread::spawn(move || {
        while let Ok(message) = receiver.recv() {
            if write_frame(&mut writer_stream, &message).is_err() {
                tracing::warn!("holder writer stopped");
                break;
            }
        }
    });
    let mut subscriber: Option<SubscriberId> = None;
    loop {
        match read_frame::<_, ServerToHolder>(&mut reader) {
            Ok(ServerToHolder::Subscribe { from }) => {
                if subscriber.is_none() {
                    tracing::info!(?from, "subscriber attached");
                    subscriber = Some(context.hub.subscribe(from, sender.clone()));
                }
            }
            Ok(ServerToHolder::Input { data }) => {
                let mut writer = context
                    .writer
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let _ = writer.write_all(&data);
                let _ = writer.flush();
            }
            Ok(ServerToHolder::Resize { size }) => {
                let master = context
                    .master
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let _ = master.resize(pty_size(size));
                drop(master);
                nudge_foreground(&context);
            }
            Ok(ServerToHolder::Nudge) => nudge_foreground(&context),
            Ok(ServerToHolder::Shutdown) => {
                context.shutdown.store(true, Ordering::SeqCst);
                child::terminate(context.group_leader, context.exited.clone());
                break;
            }
            Ok(ServerToHolder::Hello { .. }) => {}
            Err(error) => {
                tracing::warn!(%error, "holder connection ended");
                break;
            }
        }
    }
    if let Some(id) = subscriber {
        context.hub.unsubscribe(id);
    }
    drop(sender);
}
