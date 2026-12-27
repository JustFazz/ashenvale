//! Versioned client/server wire types and bounded length-prefixed framing primitives.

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
    Pong,
}

/// Client packets carried inside length-prefixed TCP frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientPacket {
    Hello { hello: ClientHello },
    Authenticate { credential: String },
    Ping,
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

/// Maximum payload size accepted by the wire framing layer (1 MiB).
pub const MAX_FRAME_SIZE: usize = 1024 * 1024;

/// Four-byte big-endian length-prefixed frame errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    FrameTooLarge { declared: usize, maximum: usize },
    EmptyFrame,
}

/// Incremental decoder for length-prefixed protocol payloads.
///
/// Each frame is encoded as a four-byte unsigned big-endian payload length,
/// followed by that many bytes. The decoder does not deserialize payloads;
/// callers should decode them into typed messages after framing succeeds.
#[derive(Debug, Default)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends bytes and returns every complete payload currently available.
    /// Incomplete headers and payloads remain buffered for the next call.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>, FrameError> {
        let mut frames = Vec::new();
        let mut offset = 0;

        while offset < bytes.len() || self.buffer.len() >= 4 {
            if self.buffer.len() < 4 {
                let needed = 4 - self.buffer.len();
                let take = needed.min(bytes.len().saturating_sub(offset));
                self.buffer.extend_from_slice(&bytes[offset..offset + take]);
                offset += take;
                if self.buffer.len() < 4 {
                    break;
                }
            }

            let declared = u32::from_be_bytes([
                self.buffer[0],
                self.buffer[1],
                self.buffer[2],
                self.buffer[3],
            ]) as usize;
            if declared == 0 {
                self.buffer.clear();
                return Err(FrameError::EmptyFrame);
            }
            if declared > MAX_FRAME_SIZE {
                self.buffer.clear();
                return Err(FrameError::FrameTooLarge {
                    declared,
                    maximum: MAX_FRAME_SIZE,
                });
            }

            let total = 4 + declared;
            let available = self.buffer.len();
            if available < total {
                let needed = total - available;
                let take = needed.min(bytes.len().saturating_sub(offset));
                self.buffer.extend_from_slice(&bytes[offset..offset + take]);
                offset += take;
                if self.buffer.len() < total {
                    break;
                }
            }

            frames.push(self.buffer[4..total].to_vec());
            self.buffer.drain(..total);
        }

        Ok(frames)
    }

    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

/// Encodes one payload using the protocol's four-byte big-endian length prefix.
pub fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    if payload.is_empty() {
        return Err(FrameError::EmptyFrame);
    }
    if payload.len() > MAX_FRAME_SIZE || payload.len() > u32::MAX as usize {
        return Err(FrameError::FrameTooLarge {
            declared: payload.len(),
            maximum: MAX_FRAME_SIZE,
        });
    }

    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(payload);
    Ok(frame)
}

#[cfg(test)]
mod framing_tests {
    use super::{encode_frame, FrameDecoder, FrameError, MAX_FRAME_SIZE};

    #[test]
    fn encodes_and_decodes_a_complete_frame() {
        let encoded = encode_frame(b"hello").unwrap();
        assert_eq!(&encoded[..4], &[0, 0, 0, 5]);
        let mut decoder = FrameDecoder::new();
        assert_eq!(decoder.push(&encoded).unwrap(), vec![b"hello".to_vec()]);
        assert_eq!(decoder.buffered_len(), 0);
    }

    #[test]
    fn accepts_header_and_payload_split_across_reads() {
        let encoded = encode_frame(b"split-payload").unwrap();
        let mut decoder = FrameDecoder::new();
        assert!(decoder.push(&encoded[..2]).unwrap().is_empty());
        assert_eq!(decoder.buffered_len(), 2);
        assert!(decoder.push(&encoded[2..6]).unwrap().is_empty());
        assert_eq!(
            decoder.push(&encoded[6..]).unwrap(),
            vec![b"split-payload".to_vec()]
        );
    }

    #[test]
    fn decodes_multiple_frames_from_one_read() {
        let mut encoded = encode_frame(b"one").unwrap();
        encoded.extend_from_slice(&encode_frame(b"two").unwrap());
        let mut decoder = FrameDecoder::new();
        assert_eq!(
            decoder.push(&encoded).unwrap(),
            vec![b"one".to_vec(), b"two".to_vec()]
        );
    }

    #[test]
    fn rejects_empty_and_oversized_frames() {
        let mut decoder = FrameDecoder::new();
        assert_eq!(decoder.push(&[0, 0, 0, 0]), Err(FrameError::EmptyFrame));

        let oversized = (MAX_FRAME_SIZE as u32 + 1).to_be_bytes();
        assert_eq!(
            decoder.push(&oversized),
            Err(FrameError::FrameTooLarge {
                declared: MAX_FRAME_SIZE + 1,
                maximum: MAX_FRAME_SIZE,
            })
        );
    }

    #[test]
    fn rejects_empty_and_oversized_payloads_when_encoding() {
        assert_eq!(encode_frame(b""), Err(FrameError::EmptyFrame));
        assert_eq!(
            encode_frame(&vec![0; MAX_FRAME_SIZE + 1]),
            Err(FrameError::FrameTooLarge {
                declared: MAX_FRAME_SIZE + 1,
                maximum: MAX_FRAME_SIZE,
            })
        );
    }
}
