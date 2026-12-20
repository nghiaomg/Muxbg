use std::path::PathBuf;

pub mod clipboard;
pub mod copy;
pub mod guard;
pub mod input;
pub mod render;
pub mod settings;

#[cfg(unix)]
pub mod attach;
pub mod request;

#[derive(Clone, Debug, Default)]
pub struct ClientOptions {
    pub session: Option<String>,
    pub socket: Option<PathBuf>,
    pub config_path: Option<PathBuf>,
}

#[cfg(unix)]
pub fn run(options: ClientOptions) -> anyhow::Result<()> {
    attach::run(options)
}

#[cfg(not(unix))]
pub fn run(_options: ClientOptions) -> anyhow::Result<()> {
    anyhow::bail!("muxbg client requires a unix platform")
}
