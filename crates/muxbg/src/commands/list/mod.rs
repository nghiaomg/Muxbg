use muxbg_proto::request::Request;
use muxbg_proto::response::Response;
use muxbg_state::paths;

use crate::cli::ListArgs;

pub fn run(args: ListArgs) -> anyhow::Result<()> {
    let socket = args.socket.unwrap_or_else(paths::control_socket);
    match muxbg_client::request::send(&socket, Request::ListSessions) {
        Ok(Response::Sessions(sessions)) => {
            if sessions.is_empty() {
                println!("no sessions");
            }
            for session in sessions {
                println!(
                    "{}: {} windows, {} panes ({} attached)",
                    session.name, session.windows, session.panes, session.attached
                );
            }
            Ok(())
        }
        Ok(Response::Error { message }) => anyhow::bail!(message),
        Ok(other) => anyhow::bail!("unexpected response: {other:?}"),
        Err(_) => {
            println!("no server running at {}", socket.display());
            Ok(())
        }
    }
}
