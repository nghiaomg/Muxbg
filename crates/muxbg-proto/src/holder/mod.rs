use serde::{Deserialize, Serialize};

use crate::geometry::Size;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerToHolder {
    Hello { version: u16 },
    Subscribe { from: Option<u64> },
    Input { data: Vec<u8> },
    Resize { size: Size },
    Nudge,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HolderToServer {
    Hello { version: u16 },
    Replay { next_seq: u64 },
    Output { seq: u64, data: Vec<u8> },
    Exited { code: Option<i32> },
}
