use muxbg_proto::client::{ClientMessage, ServerMessage};
use muxbg_proto::geometry::Size;
use muxbg_proto::ids::{ClientId, PaneId, SessionId};
use muxbg_proto::wire::tokio_wire::{read_frame, write_frame};
use tokio::net::UnixStream;
use tokio::sync::mpsc;

use crate::events::CoreEvent;

pub const CLIENT_QUEUE: usize = 8;

pub fn spawn(
    id: ClientId,
    stream: UnixStream,
    core: mpsc::Sender<CoreEvent>,
) -> mpsc::Sender<ServerMessage> {
    let (mut reader, mut writer) = stream.into_split();
    let (sender, mut receiver) = mpsc::channel::<ServerMessage>(CLIENT_QUEUE);
    tokio::spawn(async move {
        while let Some(message) = receiver.recv().await {
            if write_frame(&mut writer, &message).await.is_err() {
                break;
            }
        }
    });
    tokio::spawn(async move {
        while let Ok(message) = read_frame::<_, ClientMessage>(&mut reader).await {
            if core
                .send(CoreEvent::ClientMessage { id, message })
                .await
                .is_err()
            {
                break;
            }
        }
        let _ = core.send(CoreEvent::ClientGone { id }).await;
    });
    sender
}

pub struct ClientHandle {
    pub id: ClientId,
    pub session: Option<SessionId>,
    pub size: Size,
    pub out: mpsc::Sender<ServerMessage>,
    pub attached: bool,
    /// Attach revision the client announced, 1 for clients that announce none.
    pub revision: u16,
    /// Pane a held mouse button started in.
    pub mouse_grab: Option<PaneId>,
    /// DECSCUSR number last sent to the client, 0 being its terminal's own.
    pub cursor_style: u8,
}

impl ClientHandle {
    pub fn try_send(&self, message: ServerMessage) {
        let _ = self.out.try_send(message);
    }

    pub fn send_critical(&self, message: ServerMessage) {
        match self.out.try_send(message) {
            Ok(()) => {}
            Err(tokio::sync::mpsc::error::TrySendError::Full(message)) => {
                let sender = self.out.clone();
                tokio::spawn(async move {
                    let _ = sender.send(message).await;
                });
            }
            Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {}
        }
    }
}
