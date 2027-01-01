//! Bounded TCP and native-TLS transports for the dedicated server.
//!
//! Both listeners use
//! the same framed protocol and injected credential-verifier boundary.

use crate::{
    ConnectionHandshake, ConnectionPhase, CredentialVerifier, HandshakeError, RegionDirectory,
    SessionIdAllocator,
};
use ash_data::ContentId;
use ash_protocol::{
    encode_frame, ClientPacket, FrameDecoder, FrameError, ServerMessage, MAX_FRAME_SIZE,
    PROTOCOL_VERSION,
};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{self, BufReader};
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;

/// Maximum UTF-8 credential size accepted during authentication (8 KiB).
const MAX_CREDENTIAL_BYTES: usize = 8 * 1024;

/// Per-connection time limits for the TCP protocol.
#[derive(Debug, Clone, Copy)]
pub struct TcpServerConfig {
    pub handshake_timeout: Duration,
    pub idle_timeout: Duration,
    /// Maximum number of simultaneously active TCP connections.
    pub max_connections: usize,
}

impl Default for TcpServerConfig {
    fn default() -> Self {
        Self {
            handshake_timeout: Duration::from_secs(10),
            idle_timeout: Duration::from_secs(45),
            max_connections: 128,
        }
    }
}

/// Sliding-window limit applied to new TCP handshakes, keyed by peer IP.
#[derive(Debug)]
struct HandshakeRateLimiter {
    attempts: HashMap<IpAddr, VecDeque<Instant>>,
    window: Duration,
    max_attempts: usize,
    max_tracked_ips: usize,
}

impl Default for HandshakeRateLimiter {
    fn default() -> Self {
        Self {
            attempts: HashMap::new(),
            window: Duration::from_secs(60),
            max_attempts: 10,
            max_tracked_ips: 4096,
        }
    }
}

impl HandshakeRateLimiter {
    fn allow(&mut self, ip: IpAddr) -> bool {
        self.allow_at(ip, Instant::now())
    }

    fn allow_at(&mut self, ip: IpAddr, now: Instant) -> bool {
        // Prune expired entries globally so abandoned IPs cannot grow this map forever.
        self.attempts.retain(|_, timestamps| {
            while timestamps
                .front()
                .is_some_and(|timestamp| now.duration_since(*timestamp) >= self.window)
            {
                timestamps.pop_front();
            }
            !timestamps.is_empty()
        });

        if !self.attempts.contains_key(&ip) && self.attempts.len() >= self.max_tracked_ips {
            return false;
        }

        let timestamps = self.attempts.entry(ip).or_default();
        if timestamps.len() >= self.max_attempts {
            return false;
        }
        timestamps.push_back(now);
        true
    }
}

/// Accepts TCP connections indefinitely and handles each connection in a task.
///
/// New handshakes are limited to 10 attempts per IP per 60-second sliding window.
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
    let connection_slots = Arc::new(Semaphore::new(config.max_connections));
    let mut rate_limiter = HandshakeRateLimiter::default();
    loop {
        let (stream, peer_addr) = listener.accept().await?;
        if !rate_limiter.allow(peer_addr.ip()) {
            drop(stream);
            continue;
        }
        let Ok(connection_slot) = Arc::clone(&connection_slots).try_acquire_owned() else {
            // Do not spawn tasks or retain sockets when the server is at capacity.
            drop(stream);
            continue;
        };
        let verifier = Arc::clone(&verifier);
        let directory = Arc::clone(&directory);
        let ids = Arc::clone(&ids);
        tokio::spawn(async move {
            let _connection_slot = connection_slot;
            let _ = handle_connection(stream, region_id, verifier, directory, ids, config).await;
        });
    }
}

/// Loads a native TLS acceptor from a PEM certificate chain and private key.
/// Keep the private key outside the repository and restrict its filesystem permissions.
pub fn load_tls_acceptor(
    certificate_chain_path: impl AsRef<Path>,
    private_key_path: impl AsRef<Path>,
) -> io::Result<TlsAcceptor> {
    let mut certificate_reader = BufReader::new(File::open(certificate_chain_path)?);
    let certificates =
        rustls_pemfile::certs(&mut certificate_reader).collect::<Result<Vec<_>, _>>()?;
    if certificates.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "TLS certificate chain contains no certificates",
        ));
    }

    let mut key_reader = BufReader::new(File::open(private_key_path)?);
    let private_key = rustls_pemfile::private_key(&mut key_reader)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "TLS private key not found"))?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let server_config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?
        .with_no_client_auth()
        .with_single_cert(certificates, private_key)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    Ok(TlsAcceptor::from(Arc::new(server_config)))
}

/// Accepts TLS connections using a caller-supplied TLS configuration.
/// Certificate provisioning and rotation remain deployment responsibilities.
pub async fn serve_tls<V>(
    listener: TcpListener,
    tls_acceptor: TlsAcceptor,
    region_id: ContentId,
    verifier: Arc<V>,
    directory: Arc<Mutex<RegionDirectory>>,
    ids: Arc<SessionIdAllocator>,
    config: TcpServerConfig,
) -> io::Result<()>
where
    V: CredentialVerifier + Send + Sync + 'static,
{
    let connection_slots = Arc::new(Semaphore::new(config.max_connections));
    let mut rate_limiter = HandshakeRateLimiter::default();
    loop {
        let (stream, peer_addr) = listener.accept().await?;
        if !rate_limiter.allow(peer_addr.ip()) {
            drop(stream);
            continue;
        }
        let Ok(connection_slot) = Arc::clone(&connection_slots).try_acquire_owned() else {
            drop(stream);
            continue;
        };
        let tls_acceptor = tls_acceptor.clone();
        let verifier = Arc::clone(&verifier);
        let directory = Arc::clone(&directory);
        let ids = Arc::clone(&ids);
        tokio::spawn(async move {
            let _connection_slot = connection_slot;
            let Ok(Ok(stream)) =
                timeout(config.handshake_timeout, tls_acceptor.accept(stream)).await
            else {
                return;
            };
            let _ = handle_connection(stream, region_id, verifier, directory, ids, config).await;
        });
    }
}

async fn handle_connection<V, S>(
    mut stream: S,
    region_id: ContentId,
    verifier: Arc<V>,
    directory: Arc<Mutex<RegionDirectory>>,
    ids: Arc<SessionIdAllocator>,
    config: TcpServerConfig,
) -> io::Result<()>
where
    V: CredentialVerifier,
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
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

    // Reject oversized credentials before invoking the verifier. The outer frame
    // limit protects memory, while this smaller semantic limit bounds auth work.
    if credential.len() > MAX_CREDENTIAL_BYTES {
        let _ = write_message(
            &mut stream,
            &ServerMessage::Rejected {
                reason: "credential_too_large".to_owned(),
            },
        )
        .await;
        return Ok(());
    }

    // Credential verification can be comparatively expensive. Keep it outside
    // the shared directory lock so one login cannot stall every admission or
    // disconnect operation in the process.
    let identity = match handshake.verify_credential(&credential, verifier.as_ref()) {
        Ok(identity) => identity,
        Err(error) => {
            let reason = match error {
                HandshakeError::AuthenticationFailed => "authentication_failed",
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
    let auth_result = {
        let mut directory = directory
            .lock()
            .map_err(|_| io::Error::other("session directory lock poisoned"))?;
        handshake.admit_verified(identity, &ids, &mut directory)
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

async fn read_packet<S>(stream: &mut S, limit: Duration) -> io::Result<ClientPacket>
where
    S: tokio::io::AsyncRead + Unpin,
{
    // Apply one deadline to the complete frame. Resetting the timeout between
    // header and payload would let slow peers extend the effective read limit.
    timeout(limit, async {
        let mut header = [0_u8; 4];
        stream.read_exact(&mut header).await?;

        let length = u32::from_be_bytes(header) as usize;
        if length == 0 || length > MAX_FRAME_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid frame length: {length}"),
            ));
        }

        let mut payload = vec![0_u8; length];
        stream.read_exact(&mut payload).await?;

        serde_json::from_slice(&payload)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    })
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "frame read deadline exceeded"))?
}

async fn write_message<S>(stream: &mut S, message: &ServerMessage) -> io::Result<()>
where
    S: tokio::io::AsyncWrite + Unpin,
{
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

#[cfg(test)]
mod tests {
    use super::{serve_tcp, TcpServerConfig};
    use crate::{CredentialVerifier, RegionDirectory, SessionIdAllocator, VerifiedIdentity};
    use ash_data::{AccountId, CharacterId, ContentId};
    use ash_protocol::{encode_frame, ClientHello, ClientPacket, ServerMessage, PROTOCOL_VERSION};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::time::{sleep, timeout};

    #[test]
    fn tls_loader_rejects_an_empty_certificate_chain() {
        let certificate_path = std::env::temp_dir().join(format!(
            "ashenvale-empty-certificate-{}.pem",
            std::process::id()
        ));
        std::fs::write(&certificate_path, b"\n").expect("write empty certificate fixture");

        let error = super::load_tls_acceptor(&certificate_path, "unused-private-key.pem")
            .err()
            .expect("empty certificate chain must be rejected");
        let _ = std::fs::remove_file(&certificate_path);
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }

    struct TestVerifier;

    impl CredentialVerifier for TestVerifier {
        type Error = ();

        fn verify(&self, credential: &str) -> Result<VerifiedIdentity, Self::Error> {
            if credential != "valid-test-credential" {
                return Err(());
            }
            Ok(VerifiedIdentity::from_verified_claims(
                AccountId(101),
                CharacterId(202),
            ))
        }
    }

    async fn send_packet(stream: &mut TcpStream, packet: &ClientPacket) {
        let payload = serde_json::to_vec(packet).expect("serialize client packet");
        let frame = encode_frame(&payload).expect("encode client frame");
        stream.write_all(&frame).await.expect("write client frame");
    }

    async fn read_message(stream: &mut TcpStream) -> ServerMessage {
        let mut header = [0_u8; 4];
        stream
            .read_exact(&mut header)
            .await
            .expect("read frame header");
        let length = u32::from_be_bytes(header) as usize;
        let mut payload = vec![0_u8; length];
        stream
            .read_exact(&mut payload)
            .await
            .expect("read frame payload");
        serde_json::from_slice(&payload).expect("decode server message")
    }

    fn hello_packet() -> ClientPacket {
        ClientPacket::Hello {
            hello: ClientHello {
                protocol_version: PROTOCOL_VERSION,
                client_build: "transport-test".to_owned(),
            },
        }
    }

    #[tokio::test]
    async fn tcp_transport_completes_handshake_heartbeat_and_disconnect_cleanup() {
        let region_id = ContentId(77);
        let mut initial_directory = RegionDirectory::new();
        initial_directory
            .register_region(region_id)
            .expect("register test region");
        let directory = Arc::new(Mutex::new(initial_directory));
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let address = listener.local_addr().expect("listener address");
        let server = tokio::spawn(serve_tcp(
            listener,
            region_id,
            Arc::new(TestVerifier),
            Arc::clone(&directory),
            Arc::new(SessionIdAllocator::new()),
            TcpServerConfig {
                handshake_timeout: Duration::from_secs(2),
                idle_timeout: Duration::from_secs(2),
                max_connections: 1,
            },
        ));

        let mut client = TcpStream::connect(address)
            .await
            .expect("connect test client");
        // Keep the first connection in its handshake phase so it occupies the only slot.
        let mut excess_client = TcpStream::connect(address)
            .await
            .expect("connect excess test client");
        let mut excess_byte = [0_u8; 1];
        let excess_read = timeout(Duration::from_secs(1), excess_client.read(&mut excess_byte))
            .await
            .expect("over-capacity connection is closed promptly")
            .expect("read excess connection");
        assert_eq!(excess_read, 0, "over-capacity socket must be dropped");
        send_packet(&mut client, &hello_packet()).await;
        assert_eq!(
            read_message(&mut client).await,
            ServerMessage::Accepted {
                protocol_version: PROTOCOL_VERSION,
            }
        );

        send_packet(
            &mut client,
            &ClientPacket::Authenticate {
                credential: "valid-test-credential".to_owned(),
            },
        )
        .await;
        send_packet(&mut client, &ClientPacket::Ping).await;
        assert_eq!(read_message(&mut client).await, ServerMessage::Pong);
        assert_eq!(directory.lock().unwrap().player_count(region_id), Some(1));

        client.shutdown().await.expect("close client write half");
        timeout(Duration::from_secs(2), async {
            loop {
                if directory.lock().unwrap().player_count(region_id) == Some(0) {
                    break;
                }
                sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("server releases session after disconnect");

        server.abort();
    }

    #[tokio::test]
    async fn tcp_transport_rejects_oversized_credentials_before_verification() {
        let region_id = ContentId(79);
        let mut initial_directory = RegionDirectory::new();
        initial_directory
            .register_region(region_id)
            .expect("register test region");
        let directory = Arc::new(Mutex::new(initial_directory));
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let address = listener.local_addr().expect("listener address");
        let server = tokio::spawn(serve_tcp(
            listener,
            region_id,
            Arc::new(TestVerifier),
            Arc::clone(&directory),
            Arc::new(SessionIdAllocator::new()),
            TcpServerConfig {
                handshake_timeout: Duration::from_secs(2),
                idle_timeout: Duration::from_secs(2),
                max_connections: 1,
            },
        ));

        let mut client = TcpStream::connect(address)
            .await
            .expect("connect test client");
        send_packet(&mut client, &hello_packet()).await;
        assert_eq!(
            read_message(&mut client).await,
            ServerMessage::Accepted {
                protocol_version: PROTOCOL_VERSION,
            }
        );
        send_packet(
            &mut client,
            &ClientPacket::Authenticate {
                credential: "x".repeat(super::MAX_CREDENTIAL_BYTES + 1),
            },
        )
        .await;

        assert_eq!(
            read_message(&mut client).await,
            ServerMessage::Rejected {
                reason: "credential_too_large".to_owned(),
            }
        );
        assert_eq!(directory.lock().unwrap().player_count(region_id), Some(0));
        server.abort();
    }

    #[tokio::test]
    async fn tcp_transport_times_out_when_authentication_packet_is_incomplete() {
        let region_id = ContentId(80);
        let mut initial_directory = RegionDirectory::new();
        initial_directory
            .register_region(region_id)
            .expect("register test region");
        let directory = Arc::new(Mutex::new(initial_directory));
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let address = listener.local_addr().expect("listener address");
        let server = tokio::spawn(serve_tcp(
            listener,
            region_id,
            Arc::new(TestVerifier),
            Arc::clone(&directory),
            Arc::new(SessionIdAllocator::new()),
            TcpServerConfig {
                handshake_timeout: Duration::from_millis(150),
                idle_timeout: Duration::from_secs(2),
                max_connections: 1,
            },
        ));

        let mut client = TcpStream::connect(address)
            .await
            .expect("connect test client");
        send_packet(&mut client, &hello_packet()).await;
        assert_eq!(
            read_message(&mut client).await,
            ServerMessage::Accepted {
                protocol_version: PROTOCOL_VERSION,
            }
        );

        // Announce a frame but never send its complete payload.
        client
            .write_all(&[0, 0, 0, 64, b'{', b'}'])
            .await
            .expect("write incomplete authentication frame");
        let mut byte = [0_u8; 1];
        let read = timeout(Duration::from_secs(1), client.read(&mut byte))
            .await
            .expect("server closes stalled authentication promptly")
            .expect("read closed connection");
        assert_eq!(read, 0);
        assert_eq!(directory.lock().unwrap().player_count(region_id), Some(0));

        server.abort();
    }

    #[tokio::test]
    async fn tcp_transport_rejects_invalid_credentials_without_admission() {
        let region_id = ContentId(78);
        let mut initial_directory = RegionDirectory::new();
        initial_directory
            .register_region(region_id)
            .expect("register test region");
        let directory = Arc::new(Mutex::new(initial_directory));
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let address = listener.local_addr().expect("listener address");
        let server = tokio::spawn(serve_tcp(
            listener,
            region_id,
            Arc::new(TestVerifier),
            Arc::clone(&directory),
            Arc::new(SessionIdAllocator::new()),
            TcpServerConfig {
                handshake_timeout: Duration::from_secs(2),
                idle_timeout: Duration::from_secs(2),
                max_connections: 1,
            },
        ));

        let mut client = TcpStream::connect(address)
            .await
            .expect("connect test client");
        send_packet(&mut client, &hello_packet()).await;
        assert_eq!(
            read_message(&mut client).await,
            ServerMessage::Accepted {
                protocol_version: PROTOCOL_VERSION,
            }
        );
        send_packet(
            &mut client,
            &ClientPacket::Authenticate {
                credential: "invalid".to_owned(),
            },
        )
        .await;

        assert_eq!(
            read_message(&mut client).await,
            ServerMessage::Rejected {
                reason: "authentication_failed".to_owned(),
            }
        );
        assert_eq!(directory.lock().unwrap().player_count(region_id), Some(0));

        server.abort();
    }
}

#[cfg(test)]
mod rate_limit_tests {
    use super::HandshakeRateLimiter;
    use std::net::{IpAddr, Ipv4Addr};
    use std::time::{Duration, Instant};

    #[test]
    fn allows_ten_handshakes_per_ip_in_a_sliding_window() {
        let mut limiter = HandshakeRateLimiter::default();
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let start = Instant::now();

        for offset in 0..10 {
            assert!(limiter.allow_at(ip, start + Duration::from_secs(offset)));
        }
        assert!(!limiter.allow_at(ip, start + Duration::from_secs(11)));
    }

    #[test]
    fn expires_attempts_after_sixty_seconds() {
        let mut limiter = HandshakeRateLimiter::default();
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let start = Instant::now();

        for offset in 0..10 {
            assert!(limiter.allow_at(ip, start + Duration::from_secs(offset)));
        }
        assert!(limiter.allow_at(ip, start + Duration::from_secs(70)));
    }

    #[test]
    fn tracks_different_ips_independently() {
        let mut limiter = HandshakeRateLimiter::default();
        let first = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let second = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let now = Instant::now();

        for _ in 0..10 {
            assert!(limiter.allow_at(first, now));
        }
        assert!(!limiter.allow_at(first, now));
        assert!(limiter.allow_at(second, now));
    }

    #[test]
    fn refuses_new_ips_when_tracking_capacity_is_full() {
        let mut limiter = HandshakeRateLimiter {
            max_tracked_ips: 1,
            ..HandshakeRateLimiter::default()
        };
        let first = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let second = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let now = Instant::now();

        assert!(limiter.allow_at(first, now));
        assert!(!limiter.allow_at(second, now));
    }
}

#[cfg(test)]
mod frame_timeout_tests {
    use super::read_packet;
    use ash_protocol::{encode_frame, ClientPacket};
    use std::time::Duration;
    use tokio::io::AsyncWriteExt;
    use tokio::net::{TcpListener, TcpStream};
    use tokio::time::sleep;

    #[tokio::test]
    async fn frame_deadline_covers_header_and_payload_together() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let address = listener.local_addr().expect("listener address");
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("accept client");
            read_packet(&mut stream, Duration::from_millis(350)).await
        });

        let mut client = TcpStream::connect(address)
            .await
            .expect("connect test client");
        let payload = serde_json::to_vec(&ClientPacket::Ping).expect("serialize ping");
        let frame = encode_frame(&payload).expect("encode ping frame");

        client
            .write_all(&frame[..2])
            .await
            .expect("write partial header");
        sleep(Duration::from_millis(200)).await;
        client
            .write_all(&frame[2..4])
            .await
            .expect("complete header");
        sleep(Duration::from_millis(200)).await;
        // The server may already have closed the timed-out connection.
        let _ = client.write_all(&frame[4..]).await;

        let result = server.await.expect("join frame reader");
        assert_eq!(
            result.expect_err("whole-frame deadline must expire").kind(),
            std::io::ErrorKind::TimedOut
        );
    }
}
