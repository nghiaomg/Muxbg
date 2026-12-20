use muxbg_client::ClientOptions;

use crate::cli::AttachArgs;

fn options(args: AttachArgs) -> ClientOptions {
    ClientOptions {
        session: args.target,
        socket: args.socket,
        config_path: args.config,
    }
}

pub fn run(args: AttachArgs) -> anyhow::Result<()> {
    muxbg_client::run(options(args))
}

pub fn run_default(args: AttachArgs) -> anyhow::Result<()> {
    muxbg_client::run_default(options(args))
}
