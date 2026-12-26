use std::path::Path;

use muxbg_proto::request::Request;
use muxbg_proto::response::Response;

#[cfg(unix)]
pub fn send(socket: &Path, request: Request) -> anyhow::Result<Response> {
    use muxbg_proto::client::{ClientMessage, ServerMessage};
    use muxbg_proto::version::PROTOCOL_VERSION;
    use muxbg_proto::wire::tokio_wire::{read_frame, write_frame};
    use tokio::net::UnixStream;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let stream = UnixStream::connect(socket).await?;
        crate::check_server_owner(&stream)?;
        let (mut reader, mut writer) = stream.into_split();
        write_frame(
            &mut writer,
            &ClientMessage::Hello {
                version: PROTOCOL_VERSION,
            },
        )
        .await?;
        write_frame(&mut writer, &ClientMessage::Request { request }).await?;
        loop {
            match read_frame::<_, ServerMessage>(&mut reader).await? {
                ServerMessage::Response(response) => return Ok(response),
                ServerMessage::Error { message } => anyhow::bail!(message),
                _ => continue,
            }
        }
    })
}

#[cfg(not(unix))]
pub fn send(_socket: &Path, _request: Request) -> anyhow::Result<Response> {
    anyhow::bail!("muxbg requires a unix platform")
}
