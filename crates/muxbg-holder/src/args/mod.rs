use std::path::PathBuf;

use clap::Parser;
use muxbg_proto::geometry::Size;
use muxbg_pty::{default_shell, CommandSpec};

#[derive(Clone, Debug, Parser)]
#[command(name = "muxbg-holder", version, about = "PTY holder process for Muxbg")]
pub struct Args {
    #[arg(long)]
    pub socket: PathBuf,
    #[arg(long)]
    pub cols: u16,
    #[arg(long)]
    pub rows: u16,
    #[arg(long)]
    pub cwd: Option<PathBuf>,
    #[arg(long)]
    pub log: Option<PathBuf>,
    #[arg(long, default_value_t = 4 * 1024 * 1024)]
    pub ring_bytes: usize,
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub command: Vec<String>,
}

impl Args {
    pub fn size(&self) -> Size {
        Size::new(self.cols, self.rows)
    }

    pub fn command_spec(&self) -> CommandSpec {
        let mut spec = if self.command.is_empty() {
            default_shell()
        } else {
            CommandSpec::new(self.command[0].clone()).args(self.command[1..].iter().cloned())
        };
        if let Some(cwd) = &self.cwd {
            spec = spec.cwd(cwd);
        }
        spec.env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env("MUXBG", "1")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn parse(arguments: &[&str]) -> Args {
        Args::try_parse_from(arguments).unwrap()
    }

    #[test]
    fn cli_definition_is_valid() {
        Args::command().debug_assert();
    }

    #[test]
    fn parses_basic_arguments() {
        let args = parse(&[
            "muxbg-holder",
            "--socket",
            "/tmp/p.sock",
            "--cols",
            "80",
            "--rows",
            "24",
        ]);
        assert_eq!(args.socket, PathBuf::from("/tmp/p.sock"));
        assert_eq!(args.size(), Size::new(80, 24));
        assert!(args.command.is_empty());
    }

    #[test]
    fn parses_trailing_command() {
        let args = parse(&[
            "muxbg-holder",
            "--socket",
            "/tmp/p.sock",
            "--cols",
            "10",
            "--rows",
            "5",
            "--",
            "vim",
            "-u",
            "NONE",
        ]);
        assert_eq!(args.command, vec!["vim", "-u", "NONE"]);
        assert_eq!(args.command_spec().program, "vim");
    }

    #[test]
    fn command_spec_sets_terminal_env() {
        let args = parse(&[
            "muxbg-holder",
            "--socket",
            "/tmp/p.sock",
            "--cols",
            "10",
            "--rows",
            "5",
            "sh",
        ]);
        let spec = args.command_spec();
        assert!(spec
            .env
            .iter()
            .any(|(key, value)| key == "TERM" && value == "xterm-256color"));
        assert!(spec.env.iter().any(|(key, _)| key == "MUXBG"));
    }
}
