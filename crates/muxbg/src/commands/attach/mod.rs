use muxbg_client::ClientOptions;

use crate::cli::AttachArgs;

pub fn run(args: AttachArgs) -> anyhow::Result<()> {
    muxbg_client::run(ClientOptions {
        session: args.target,
        socket: args.socket,
        config_path: args.config,
    })
}
