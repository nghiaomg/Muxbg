use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::frame::Render;
use crate::geometry::Size;
use crate::key::Key;
use crate::request::Request;
use crate::response::Response;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Input {
    Key(Key),
    Paste(String),
    Scroll { up: bool, lines: u16 },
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome { version: u16, session: String },
    Render(Render),
    Response(Response),
    Error { message: String },
    Detached,
    SessionEnded,
    Bell,
    Clipboard { data: String },
}
