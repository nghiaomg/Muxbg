use muxbg_proto::request::Request;
use muxbg_proto::response::Response;
use muxbg_state::paths;

use crate::cli::KillArgs;

pub fn run(args: KillArgs) -> anyhow::Result<()> {
    let socket = args.socket.unwrap_or_else(paths::control_socket);
    match muxbg_client::request::send(
        &socket,
        Request::KillSession {
            name: args.target,
            id: args.id,
        },
    ) {
        Ok(Response::Ok) => Ok(()),
        Ok(Response::Error { message }) => anyhow::bail!(message),
        Ok(other) => anyhow::bail!("unexpected response: {other:?}"),
        Err(_) => anyhow::bail!("no server running at {}", socket.display()),
    }
}
