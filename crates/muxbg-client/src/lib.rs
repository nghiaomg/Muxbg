use std::path::{Path, PathBuf};

pub mod clipboard;
pub mod copy;
pub mod guard;
pub mod input;
pub mod prompt;
pub mod render;
pub mod settings;
pub mod welcome;

#[cfg(unix)]
pub mod attach;
pub mod request;

#[derive(Clone, Debug, Default)]
pub struct ClientOptions {
    pub session: Option<String>,
    pub socket: Option<PathBuf>,
    pub config_path: Option<PathBuf>,
}

pub fn server_start_error(socket: &Path) -> String {
    format!(
        "muxbg server did not start at {}\nrun `muxbg server --foreground` to see why, or check the logs in {}",
        socket.display(),
        muxbg_state::paths::log_dir().display()
    )
}

/// Refuses a socket served by another user, who would otherwise receive every keystroke.
#[cfg(unix)]
fn check_server_owner(stream: &tokio::net::UnixStream) -> anyhow::Result<()> {
    let owner = stream.peer_cred()?.uid();
    anyhow::ensure!(
        owner == muxbg_state::paths::current_uid(),
        "refusing to use a muxbg server that belongs to user id {owner}"
    );
    Ok(())
}

#[cfg(unix)]
pub fn run(options: ClientOptions) -> anyhow::Result<()> {
    attach::run(options, false)
}

#[cfg(unix)]
pub fn run_default(options: ClientOptions) -> anyhow::Result<()> {
    attach::run(options, true)
}

#[cfg(not(unix))]
pub fn run(_options: ClientOptions) -> anyhow::Result<()> {
    anyhow::bail!("muxbg client requires a unix platform")
}

#[cfg(not(unix))]
pub fn run_default(_options: ClientOptions) -> anyhow::Result<()> {
    anyhow::bail!("muxbg client requires a unix platform")
}
