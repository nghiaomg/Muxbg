pub const PROTOCOL_VERSION: u16 = 1;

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
