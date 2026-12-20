use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use muxbg_pty::pty::Child;

use crate::hub::Hub;

pub fn read_loop(mut reader: Box<dyn Read + Send>, hub: Arc<Hub>) {
    let mut buffer = [0u8; 64 * 1024];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hub.publish(&buffer[..n]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
}

pub fn wait_loop(mut child: Box<dyn Child + Send + Sync>, hub: Arc<Hub>, exited: Arc<AtomicBool>) {
    let code = loop {
        match child.wait() {
            Ok(status) => break status.exit_code() as i32,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                tracing::error!(%error, "failed to wait for child");
                return;
            }
        }
    };
    tracing::info!(code, "child exited");
    exited.store(true, Ordering::SeqCst);
    hub.notify_exited(Some(code));
}

pub fn signal_group(group: Option<u32>, signal: i32) {
    if let Some(pid) = group {
        unsafe {
            libc::kill(-(pid as i32), signal);
        }
    }
}

pub fn nudge(group: Option<u32>) {
    signal_group(group, libc::SIGWINCH);
}

pub fn terminate(group: Option<u32>, exited: Arc<AtomicBool>) {
    signal_group(group, libc::SIGTERM);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        if !exited.load(Ordering::SeqCst) {
            signal_group(group, libc::SIGKILL);
        }
    });
}
