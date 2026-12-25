pub mod cwd;
pub mod holder;
pub mod input;
pub mod options;
pub mod pane;
pub mod persist;
pub mod render;
pub mod session;
pub mod status;
pub mod window;

#[cfg(unix)]
pub mod attach;
#[cfg(unix)]
pub mod client;
#[cfg(unix)]
pub mod commands;
#[cfg(unix)]
pub mod daemon;
#[cfg(unix)]
pub mod events;
#[cfg(unix)]
pub mod restore;
#[cfg(unix)]
pub mod runtime;

pub use options::ServerOptions;

#[cfg(unix)]
pub use runtime::run;

#[cfg(not(unix))]
pub fn run(_options: ServerOptions) -> anyhow::Result<()> {
    anyhow::bail!("muxbg-server requires a unix platform")
}
