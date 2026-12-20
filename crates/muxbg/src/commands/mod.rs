pub mod attach;
pub mod kill;
pub mod list;
pub mod new;
pub mod server;

use crate::cli::{Cli, Commands};

pub fn dispatch(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Some(Commands::Attach(args)) => attach::run(args),
        Some(Commands::New(args)) => new::run(args),
        Some(Commands::Ls(args)) => list::run(args),
        Some(Commands::KillSession(args)) => kill::run(args),
        Some(Commands::Server(args)) => server::run(args),
        None => attach::run_default(cli.attach),
    }
}
