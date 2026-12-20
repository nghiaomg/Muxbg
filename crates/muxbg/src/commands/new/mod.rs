use std::path::Path;
use std::time::Duration;

use muxbg_proto::request::Request;
use muxbg_proto::response::Response;
use muxbg_state::paths;

use crate::cli::NewArgs;

pub fn run(args: NewArgs) -> anyhow::Result<()> {
    let socket = args.socket.unwrap_or_else(paths::control_socket);
    let request = Request::NewSession {
        name: args.name.or(args.session),
        cwd: args.cwd.map(|cwd| cwd.to_string_lossy().into_owned()),
    };
    match send_with_autostart(&socket, request)? {
        Response::SessionCreated { name } => {
            println!("{name}");
            Ok(())
        }
        Response::Error { message } => anyhow::bail!(message),
        other => anyhow::bail!("unexpected response: {other:?}"),
    }
}

fn send_with_autostart(socket: &Path, request: Request) -> anyhow::Result<Response> {
    if let Ok(response) = muxbg_client::request::send(socket, request.clone()) {
        return Ok(response);
    }
    start_server(socket)?;
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(100));
        if let Ok(response) = muxbg_client::request::send(socket, request.clone()) {
            return Ok(response);
        }
    }
    anyhow::bail!("server did not start at {}", socket.display())
}

fn start_server(socket: &Path) -> anyhow::Result<()> {
    let executable = std::env::current_exe()?;
    let status = std::process::Command::new(executable)
        .arg("server")
        .arg("--socket")
        .arg(socket)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    let _ = status;
    Ok(())
}
