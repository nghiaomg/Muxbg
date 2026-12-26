pub const PROTOCOL_VERSION: u16 = 1;

/// Revision of the client and server messages, announced in `Welcome` and `Revision`.
/// A revision only appends messages, so it leaves `PROTOCOL_VERSION`, which holders
/// that outlive an upgrade also check, unchanged.
pub const ATTACH_REVISION: u16 = 3;

/// First revision with mouse events and cursor styles.
pub const MOUSE_AND_CURSOR: u16 = 2;

/// First revision that hands copy mode a pane's history.
pub const COPY_HISTORY: u16 = 3;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HandshakeError {
    #[error("protocol mismatch: peer speaks version {peer}, this build speaks {local}")]
    VersionMismatch { peer: u16, local: u16 },
}

pub fn check(peer: u16) -> Result<(), HandshakeError> {
    if peer == PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(HandshakeError::VersionMismatch {
            peer,
            local: PROTOCOL_VERSION,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_matching_version() {
        assert!(check(PROTOCOL_VERSION).is_ok());
    }

    #[test]
    fn rejects_other_version() {
        assert_eq!(
            check(PROTOCOL_VERSION + 1),
            Err(HandshakeError::VersionMismatch {
                peer: PROTOCOL_VERSION + 1,
                local: PROTOCOL_VERSION
            })
        );
    }
}
