use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    ListSessions,
    NewSession {
        name: Option<String>,
        cwd: Option<String>,
    },
    KillSession {
        name: Option<String>,
        id: Option<u64>,
    },
    HasSession {
        name: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_roundtrip_shape() {
        let request = Request::NewSession {
            name: Some("work".into()),
            cwd: None,
        };
        match request {
            Request::NewSession { name, .. } => assert_eq!(name.as_deref(), Some("work")),
            _ => panic!("unexpected variant"),
        }
    }
}
