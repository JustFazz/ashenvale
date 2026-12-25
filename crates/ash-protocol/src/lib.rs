//! Versioned client/server protocol primitives. Transport is not implemented in G1.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientHello {
    pub protocol_version: u16,
    pub client_build: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    Accepted { protocol_version: u16 },
    Rejected { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compatibility {
    Compatible,
    Reject { client: u16, server: u16 },
}

pub const fn check_compatibility(client: u16, server: u16) -> Compatibility {
    if client == server {
        Compatibility::Compatible
    } else {
        Compatibility::Reject { client, server }
    }
}

#[cfg(test)]
mod tests {
    use super::{check_compatibility, ClientHello, Compatibility, PROTOCOL_VERSION};

    #[test]
    fn hello_round_trips_as_json() {
        let message = ClientHello {
            protocol_version: PROTOCOL_VERSION,
            client_build: "dev".to_owned(),
        };
        let encoded = serde_json::to_string(&message).expect("serialize hello");
        let decoded: ClientHello = serde_json::from_str(&encoded).expect("deserialize hello");
        assert_eq!(decoded, message);
    }

    #[test]
    fn incompatible_protocol_versions_are_rejected() {
        assert_eq!(check_compatibility(1, 1), Compatibility::Compatible);
        assert_eq!(
            check_compatibility(1, 2),
            Compatibility::Reject {
                client: 1,
                server: 2
            }
        );
    }
}
