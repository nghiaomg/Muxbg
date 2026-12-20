#![cfg_attr(not(unix), allow(dead_code))]

mod args;
mod hub;
mod ring;
mod subscribers;

#[cfg(unix)]
mod child;
#[cfg(unix)]
mod daemon;
#[cfg(unix)]
mod ipc;
#[cfg(unix)]
mod session;

use std::path::Path;

use clap::Parser;

fn main() -> anyhow::Result<()> {
    let args = args::Args::parse();
    let _guard = args.log.as_deref().and_then(init_logging);
    install_panic_hook();
    #[cfg(unix)]
    {
        session::run(args)
    }
    #[cfg(not(unix))]
    {
        let _ = &args;
        anyhow::bail!("muxbg-holder is only supported on unix platforms")
    }
}

fn init_logging(path: &Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .init();
    Some(guard)
}

fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(panic = %info, "panic");
        default(info);
    }));
}
