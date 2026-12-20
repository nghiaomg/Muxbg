use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "muxbg",
    version,
    about = "A resilient terminal multiplexer",
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
    #[command(flatten)]
    pub attach: AttachArgs,
}

#[derive(Clone, Debug, Default, Args)]
pub struct AttachArgs {
    #[arg(short = 't', long = "target")]
    pub target: Option<String>,
    #[arg(short = 'c', long = "config")]
    pub config: Option<PathBuf>,
    #[arg(long)]
    pub socket: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct NewArgs {
    #[arg(value_name = "NAME")]
    pub name: Option<String>,
    #[arg(short = 's', long = "session")]
    pub session: Option<String>,
    #[arg(short = 'c', long = "cwd")]
    pub cwd: Option<PathBuf>,
    #[arg(long)]
    pub socket: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    #[arg(long)]
    pub socket: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct KillArgs {
    #[arg(value_name = "SESSION_ID", conflicts_with = "target")]
    pub id: Option<u64>,
    #[arg(short = 't', long = "target")]
    pub target: Option<String>,
    #[arg(long)]
    pub socket: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct ServerArgs {
    #[arg(long)]
    pub foreground: bool,
    #[arg(short = 'c', long = "config")]
    pub config: Option<PathBuf>,
    #[arg(long)]
    pub socket: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(
        about = "Attach to a session (a, at)",
        visible_aliases = ["a", "at"],
        aliases = ["att", "connect"]
    )]
    Attach(AttachArgs),
    #[command(
        about = "Create a session (n)",
        visible_aliases = ["n"],
        aliases = ["new-session", "create"]
    )]
    New(NewArgs),
    #[command(
        about = "List sessions (l)",
        visible_aliases = ["l"],
        aliases = ["list", "list-sessions"]
    )]
    Ls(ListArgs),
    #[command(
        about = "Kill a session (k)",
        visible_aliases = ["k"],
        aliases = ["kill", "ks", "kill-sess"]
    )]
    KillSession(KillArgs),
    #[command(
        about = "Run the server (s)",
        visible_aliases = ["s"],
        aliases = ["srv", "start", "daemon"]
    )]
    Server(ServerArgs),
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn no_subcommand_uses_default_attach() {
        let cli = Cli::parse_from(["muxbg", "-t", "work"]);
        assert!(cli.command.is_none());
        assert_eq!(cli.attach.target.as_deref(), Some("work"));
    }

    #[test]
    fn parses_new() {
        let cli = Cli::parse_from(["muxbg", "new", "-s", "dev", "-c", "/tmp"]);
        match cli.command {
            Some(Commands::New(args)) => {
                assert_eq!(args.session.as_deref(), Some("dev"));
                assert_eq!(args.cwd.as_deref(), Some(std::path::Path::new("/tmp")));
            }
            _ => panic!("expected new"),
        }
    }

    #[test]
    fn parses_new_with_positional_name() {
        let cli = Cli::parse_from(["muxbg", "new", "ec"]);
        match cli.command {
            Some(Commands::New(args)) => {
                assert_eq!(args.name.as_deref(), Some("ec"));
                assert_eq!(args.session, None);
            }
            _ => panic!("expected new"),
        }
    }

    #[test]
    fn parses_kill_by_id() {
        let cli = Cli::parse_from(["muxbg", "k", "3"]);
        match cli.command {
            Some(Commands::KillSession(args)) => {
                assert_eq!(args.id, Some(3));
                assert_eq!(args.target, None);
            }
            _ => panic!("expected kill-session"),
        }
    }

    #[test]
    fn parses_kill_by_name() {
        let cli = Cli::parse_from(["muxbg", "kill-session", "-t", "work"]);
        match cli.command {
            Some(Commands::KillSession(args)) => {
                assert_eq!(args.id, None);
                assert_eq!(args.target.as_deref(), Some("work"));
            }
            _ => panic!("expected kill-session"),
        }
    }

    #[test]
    fn kill_rejects_id_and_name_together() {
        assert!(Cli::try_parse_from(["muxbg", "k", "3", "-t", "main"]).is_err());
    }

    #[test]
    fn parses_server() {
        let cli = Cli::parse_from(["muxbg", "server", "--foreground"]);
        match cli.command {
            Some(Commands::Server(args)) => assert!(args.foreground),
            _ => panic!("expected server"),
        }
    }

    #[test]
    fn resolves_short_aliases() {
        assert!(matches!(
            Cli::parse_from(["muxbg", "a"]).command,
            Some(Commands::Attach(_))
        ));
        assert!(matches!(
            Cli::parse_from(["muxbg", "at"]).command,
            Some(Commands::Attach(_))
        ));
        assert!(matches!(
            Cli::parse_from(["muxbg", "n"]).command,
            Some(Commands::New(_))
        ));
        assert!(matches!(
            Cli::parse_from(["muxbg", "l"]).command,
            Some(Commands::Ls(_))
        ));
        assert!(matches!(
            Cli::parse_from(["muxbg", "k"]).command,
            Some(Commands::KillSession(_))
        ));
        assert!(matches!(
            Cli::parse_from(["muxbg", "s"]).command,
            Some(Commands::Server(_))
        ));
    }

    #[test]
    fn resolves_long_aliases() {
        assert!(matches!(
            Cli::parse_from(["muxbg", "list-sessions"]).command,
            Some(Commands::Ls(_))
        ));
        assert!(matches!(
            Cli::parse_from(["muxbg", "new-session"]).command,
            Some(Commands::New(_))
        ));
        assert!(matches!(
            Cli::parse_from(["muxbg", "kill"]).command,
            Some(Commands::KillSession(_))
        ));
    }
}
