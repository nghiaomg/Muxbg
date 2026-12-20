use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: u64,
    pub name: String,
    pub windows: u32,
    pub panes: u32,
    pub attached: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    Sessions(Vec<SessionInfo>),
    SessionCreated { name: String },
    Ok,
    Error { message: String },
}
