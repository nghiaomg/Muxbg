use serde::de::DeserializeOwned;
use serde::Serialize;
use std::io::{Read, Write};

pub const MAX_FRAME: usize = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum WireError {
    #[error("connection closed")]
    Closed,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("encoding error: {0}")]
    Encode(#[from] postcard::Error),
    #[error("frame too large: {0} bytes")]
    TooLarge(usize),
}

fn length_prefix(len: usize) -> Result<[u8; 4], WireError> {
    if len > MAX_FRAME {
        return Err(WireError::TooLarge(len));
    }
    Ok((len as u32).to_be_bytes())
}

pub fn write_frame<W, T>(writer: &mut W, message: &T) -> Result<(), WireError>
where
    W: Write,
    T: Serialize,
{
    let payload = postcard::to_allocvec(message)?;
    writer.write_all(&length_prefix(payload.len())?)?;
    writer.write_all(&payload)?;
    writer.flush()?;
    Ok(())
}

pub fn read_frame<R, T>(reader: &mut R) -> Result<T, WireError>
where
    R: Read,
    T: DeserializeOwned,
{
    let mut header = [0u8; 4];
    match reader.read_exact(&mut header) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
            return Err(WireError::Closed)
        }
        Err(err) => return Err(WireError::Io(err)),
    }
    let len = u32::from_be_bytes(header) as usize;
    if len > MAX_FRAME {
        return Err(WireError::TooLarge(len));
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;
    Ok(postcard::from_bytes(&payload)?)
}

#[cfg(feature = "tokio")]
pub mod tokio_wire {
    use super::{length_prefix, WireError, MAX_FRAME};
    use serde::de::DeserializeOwned;
    use serde::Serialize;
    use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

    pub async fn write_frame<W, T>(writer: &mut W, message: &T) -> Result<(), WireError>
    where
        W: AsyncWrite + Unpin,
        T: Serialize,
    {
        let payload = postcard::to_allocvec(message)?;
        writer.write_all(&length_prefix(payload.len())?).await?;
        writer.write_all(&payload).await?;
        writer.flush().await?;
        Ok(())
    }

    pub async fn read_frame<R, T>(reader: &mut R) -> Result<T, WireError>
    where
        R: AsyncRead + Unpin,
        T: DeserializeOwned,
    {
        let mut header = [0u8; 4];
        match reader.read_exact(&mut header).await {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                return Err(WireError::Closed)
            }
            Err(err) => return Err(WireError::Io(err)),
        }
        let len = u32::from_be_bytes(header) as usize;
        if len > MAX_FRAME {
            return Err(WireError::TooLarge(len));
        }
        let mut payload = vec![0u8; len];
        reader.read_exact(&mut payload).await?;
        Ok(postcard::from_bytes(&payload)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::ClientMessage;
    use crate::geometry::Size;
    use std::io::Cursor;

    #[test]
    fn roundtrip_message() {
        let message = ClientMessage::Attach {
            session: Some("main".into()),
            size: Size::new(120, 40),
            cwd: None,
        };
        let mut buffer = Vec::new();
        write_frame(&mut buffer, &message).unwrap();
        let mut cursor = Cursor::new(buffer);
        let decoded: ClientMessage = read_frame(&mut cursor).unwrap();
        assert_eq!(decoded, message);
    }

    #[test]
    fn empty_stream_is_closed() {
        let mut cursor = Cursor::new(Vec::<u8>::new());
        let result: Result<ClientMessage, _> = read_frame(&mut cursor);
        assert!(matches!(result, Err(WireError::Closed)));
    }

    #[test]
    fn oversized_length_is_rejected() {
        let mut cursor = Cursor::new(((MAX_FRAME + 1) as u32).to_be_bytes().to_vec());
        let result: Result<ClientMessage, _> = read_frame(&mut cursor);
        assert!(matches!(result, Err(WireError::TooLarge(_))));
    }

    #[test]
    fn truncated_payload_is_an_io_error() {
        let message = ClientMessage::Detach;
        let mut buffer = Vec::new();
        write_frame(&mut buffer, &message).unwrap();
        buffer.truncate(buffer.len() - 1);
        let mut cursor = Cursor::new(buffer);
        let result: Result<ClientMessage, _> = read_frame(&mut cursor);
        assert!(matches!(result, Err(WireError::Io(_))));
    }
}
