//! Bounded TCP transport for the dedicated server.
//!
//! The listener is dependency-injected with a credential verifier. It does not
//! provide TLS; deploy behind a TLS terminator or add native TLS before public use.

use crate::{
    ConnectionHandshake, ConnectionPhase, CredentialVerifier, HandshakeError, RegionDirectory,
    SessionIdAllocator,
};
use ash_data::ContentId;
use ash_protocol::{
    encode_frame, ClientPacket, FrameError, FrameDecoder, ServerMessage, MAX_FRAME_SIZE,
    PROTOCOL_VERSION,
};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

/// Per-connection time limits for the TCP protocol.
#[derive(Debug, Clone, Copy)]
pub struct TcpServerConfig {
    pub handshake_timeout: Duration,
    pub idle_timeout: Duration,
}

impl Default for TcpServerConfig {
    fn default() -> Self {
        Self {
            handshake_timeout: Duration::from_secs(10),
            idle_timeout: Duration::from_secs(45),
        }
    }
}

/// Accepts TCP connections indefinitely and handles each connection in a task.
///
/// A single shared directory enforces global account/character uniqueness.
/// The verifier must validate credentials and character ownership.
pub async fn serve_tcp<V>(
    listener: TcpListener,
    region_id: ContentId,
    verifier: Arc<V>,
    directory: Arc<Mutex<RegionDirectory>>,
    ids: Arc<SessionIdAllocator>,
    config: TcpServerConfig,
) -> io::Result<()>
where
    V: CredentialVerifier + Send + Sync + 'static,
{
    loop {
        let (stream, _) = listener.accept().await?;
        let verifier = Arc::clone(&verifier);
        let directory = Arc::clone(&directory);
        let ids = Arc::clone(&ids);
        tokio::spawn(async move {
            let _ = handle_connection(stream, region_id, verifier, directory, ids, config).await;
        });
    }
}

async fn handle_connection<V>(
    mut stream: TcpStream,
    region_id: ContentId,
    verifier: Arc<V>,
    directory: Arc<Mutex<RegionDirectory>>,
    ids: Arc<SessionIdAllocator>,
    config: TcpServerConfig,
) -> io::Result<()>
where
    V: CredentialVerifier,
{
    let mut handshake = ConnectionHandshake::new(region_id);
    let hello = read_packet(&mut stream, config.handshake_timeout).await?;
    let hello = match hello {
        ClientPacket::Hello { hello } => hello,
        _ => {
            return write_message(
                &mut stream,
                &ServerMessage::Rejected {
                    reason: "hello_required".to_owned(),
                },
            )
            .await
        }
    };

    if let Err(error) = handshake.receive_hello(&hello) {
        let reason = match error {
            HandshakeError::IncompatibleProtocol { .. } => "protocol_mismatch",
            _ => "invalid_handshake",
        };
        return write_message(
            &mut stream,
            &ServerMessage::Rejected {
                reason: reason.to_owned(),
            },
        )
        .await;
    }

    write_message(
        &mut stream,
        &ServerMessage::Accepted {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await?;

    let auth = read_packet(&mut stream, config.handshake_timeout).await?;
    let credential = match auth {
        ClientPacket::Authenticate { credential } => credential,
        _ => {
            return write_message(
                &mut stream,
                &ServerMessage::Rejected {
                    reason: "authentication_required".to_owned(),
                },
            )
            .await;
        }
    };

    let auth_result = {
        let mut directory = directory
            .lock()
            .map_err(|_| io::Error::other("session directory lock poisoned"))?;
        handshake.authenticate(&credential, verifier.as_ref(), &ids, &mut directory)
    };
    let session_id = match auth_result {
        Ok(session_id) => session_id,
        Err(error) => {
            let reason = match error {
                HandshakeError::AuthenticationFailed => "authentication_failed",
                HandshakeError::Admission(_) => "region_admission_failed",
                _ => "handshake_failed",
            };
            let _ = write_message(
                &mut stream,
                &ServerMessage::Rejected {
                    reason: reason.to_owned(),
                },
            )
            .await;
            return Ok(());
        }
    };

    let result = loop {
        match read_packet(&mut stream, config.idle_timeout).await {
            Ok(ClientPacket::Ping) => {
                if let Err(error) = write_message(&mut stream, &ServerMessage::Pong).await {
                    break Err(error);
                }
            }
            Ok(_) => break Ok(()),
            Err(error) if error.kind() == io::ErrorKind::TimedOut => break Ok(()),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => break Ok(()),
            Err(error) => break Err(error),
        }
    };

    if handshake.phase() == ConnectionPhase::Admitted(session_id) {
        if let Ok(mut directory) = directory.lock() {
            handshake.close(&mut directory);
        }
    }
    result
}

async fn read_packet(stream: &mut TcpStream, limit: Duration) -> io::Result<ClientPacket> {
    let mut header = [0_u8; 4];
    timeout(limit, stream.read_exact(&mut header))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "frame header timeout"))??;

    let length = u32::from_be_bytes(header) as usize;
    if length == 0 || length > MAX_FRAME_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid frame length: {length}"),
        ));
    }

    let mut payload = vec![0_u8; length];
    timeout(limit, stream.read_exact(&mut payload))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "frame payload timeout"))??;

    serde_json::from_slice(&payload)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

async fn write_message(stream: &mut TcpStream, message: &ServerMessage) -> io::Result<()> {
    let payload = serde_json::to_vec(message)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let frame = encode_frame(&payload).map_err(frame_error_to_io)?;
    stream.write_all(&frame).await
}

fn frame_error_to_io(error: FrameError) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("frame error: {error:?}"),
    )
}

/// Exposes the incremental decoder to custom transports and integration tests.
pub fn decode_tcp_frames(
    decoder: &mut FrameDecoder,
    bytes: &[u8],
) -> Result<Vec<Vec<u8>>, FrameError> {
    decoder.push(bytes)
}
