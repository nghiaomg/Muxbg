use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::frame::{CopyLine, Render};
use crate::geometry::Size;
use crate::ids::PaneId;
use crate::key::Key;
use crate::mouse::Mouse;
use crate::request::Request;
use crate::response::Response;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Input {
    Key(Key),
    Paste(String),
    Scroll { up: bool, lines: u16 },
    Mouse(Mouse),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMessage {
    Hello {
        version: u16,
    },
    Request {
        request: Request,
    },
    Attach {
        session: Option<String>,
        size: Size,
        cwd: Option<String>,
    },
    Resize {
        size: Size,
    },
    Input {
        input: Input,
    },
    Command {
        command: Command,
    },
    Detach,
    /// Sent only to a server whose `Welcome` announced a revision that knows it.
    Revision {
        revision: u16,
    },
    /// Asks for the active pane's history and screen.
    CopyRequest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome {
        version: u16,
        session: String,
    },
    Render(Render),
    Response(Response),
    Error {
        message: String,
    },
    Detached,
    SessionEnded,
    Bell,
    Clipboard {
        data: String,
    },
    /// DECSCUSR number, sent only to clients that announced a revision.
    CursorStyle {
        style: u8,
    },
    /// Answer to `CopyRequest`. `top` is the index of the first line on screen.
    CopyBuffer {
        pane: PaneId,
        lines: Vec<CopyLine>,
        top: u32,
    },
}
