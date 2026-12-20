use muxbg_proto::client::ClientMessage;
use muxbg_proto::ids::{ClientId, PaneId};
use tokio::net::UnixStream;

use crate::holder::HolderLink;

pub enum CoreEvent {
    ClientAccepted {
        stream: UnixStream,
    },
    ClientMessage {
        id: ClientId,
        message: ClientMessage,
    },
    ClientGone {
        id: ClientId,
    },
    HolderReady {
        pane: PaneId,
        link: HolderLink,
    },
    HolderOutput {
        pane: PaneId,
        seq: u64,
        data: Vec<u8>,
    },
    HolderReplayDone {
        pane: PaneId,
        next_seq: u64,
    },
    HolderExited {
        pane: PaneId,
        code: Option<i32>,
    },
    HolderGone {
        pane: PaneId,
    },
    HolderLost {
        pane: PaneId,
    },
}
