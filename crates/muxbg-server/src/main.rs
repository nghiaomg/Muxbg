use std::path::PathBuf;

use clap::Parser;
use muxbg_server::{run, ServerOptions};

#[derive(Debug, Parser)]
#[command(name = "muxbg-server", version, about = "Muxbg session server")]
struct Args {
    #[arg(long, short)]
    config: Option<PathBuf>,
    #[arg(long)]
    socket: Option<PathBuf>,
    #[arg(long)]
    foreground: bool,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    run(ServerOptions {
        config_path: args.config,
        socket: args.socket,
        foreground: args.foreground,
    })
}
