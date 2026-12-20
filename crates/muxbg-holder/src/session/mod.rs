use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use muxbg_pty::PtyProcess;

use crate::args::Args;
use crate::child;
use crate::daemon;
use crate::hub::Hub;
use crate::ipc;

pub fn run(args: Args) -> anyhow::Result<()> {
    let shutdown = daemon::prepare()?;
    let exited = Arc::new(AtomicBool::new(false));
    let process = PtyProcess::spawn(&args.command_spec(), args.size())?;
    let parts = process.into_parts()?;
    let group_leader = parts.master.process_group_leader().map(|pid| pid as u32);
    let hub = Arc::new(Hub::new(args.ring_bytes));
    let master = Arc::new(Mutex::new(parts.master));
    let writer = Arc::new(Mutex::new(parts.writer));
    let listener = ipc::bind(&args.socket)?;
    let reader_hub = hub.clone();
    thread::spawn(move || child::read_loop(parts.reader, reader_hub));
    let waiter_hub = hub.clone();
    let waiter_exited = exited.clone();
    thread::spawn(move || child::wait_loop(parts.child, waiter_hub, waiter_exited));
    let context = ipc::Context {
        hub,
        master,
        writer,
        group_leader,
        shutdown: shutdown.clone(),
        exited: exited.clone(),
    };
    ipc::accept_loop(listener, context, exited, shutdown, Duration::from_secs(5));
    let _ = std::fs::remove_file(&args.socket);
    Ok(())
}
