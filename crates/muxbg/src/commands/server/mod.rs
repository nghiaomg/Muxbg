use muxbg_server::ServerOptions;

use crate::cli::ServerArgs;

pub fn run(args: ServerArgs) -> anyhow::Result<()> {
    muxbg_server::run(ServerOptions {
        config_path: args.config,
        socket: args.socket,
        foreground: args.foreground,
    })
}
