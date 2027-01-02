//! Server-side region session admission and TCP transport primitives.
//!
//! The TCP adapter is implemented in `transport`; it uses an injected credential
//! verifier and calls session admission only after identity verification. Production
//! listener startup still requires TLS and a production authentication provider.

mod identity;
pub use identity::{
    resolve_firebase_identity, AccountCharacterResolver, IdentityResolutionError,
};

use ash_data::{AccountId, CharacterId, ContentId};
use ash_protocol::{check_compatibility, ClientHello, Compatibility, PROTOCOL_VERSION};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};

/// Maximum number of concurrently admitted player sessions in one region.
pub const MAX_PLAYERS_PER_REGION: usize = 16;

/// Opaque runtime identity for one authenticated connection/session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(pub u128);

/// Identity tuple supplied by the authenticated server boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerSession {
    pub session_id: SessionId,
    pub account_id: AccountId,
    pub character_id: CharacterId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionError {
    RegionFull { capacity: usize },
    DuplicateSession(SessionId),
    CharacterAlreadyOnline(CharacterId),
}

/// Tracks active player sessions for exactly one region instance.
///
/// This is admission bookkeeping, not a network transport or authentication
/// implementation. Callers must authenticate identities before admission.
#[derive(Debug)]
pub struct RegionSession {
    region_id: ContentId,
    capacity: usize,
    sessions: BTreeMap<SessionId, PlayerSession>,
    online_characters: BTreeSet<CharacterId>,
}

impl RegionSession {
    pub fn new(region_id: ContentId) -> Self {
        Self::with_capacity(region_id, MAX_PLAYERS_PER_REGION)
    }

    /// Configurable capacity is useful for tests and controlled deployments.
    /// Production callers should use `new` to enforce the project limit of 16.
    pub fn with_capacity(region_id: ContentId, capacity: usize) -> Self {
        Self {
            region_id,
            capacity,
            sessions: BTreeMap::new(),
            online_characters: BTreeSet::new(),
        }
    }

    pub const fn region_id(&self) -> ContentId {
        self.region_id
    }
    pub const fn capacity(&self) -> usize {
        self.capacity
    }
    pub fn player_count(&self) -> usize {
        self.sessions.len()
    }
    pub fn is_full(&self) -> bool {
        self.player_count() >= self.capacity
    }
    pub fn contains_session(&self, id: SessionId) -> bool {
        self.sessions.contains_key(&id)
    }

    pub fn admit(&mut self, player: PlayerSession) -> Result<(), AdmissionError> {
        if self.sessions.contains_key(&player.session_id) {
            return Err(AdmissionError::DuplicateSession(player.session_id));
        }
        if self.online_characters.contains(&player.character_id) {
            return Err(AdmissionError::CharacterAlreadyOnline(player.character_id));
        }
        if self.is_full() {
            return Err(AdmissionError::RegionFull {
                capacity: self.capacity,
            });
        }
        self.online_characters.insert(player.character_id);
        self.sessions.insert(player.session_id, player);
        Ok(())
    }

    /// Removes only the specified connection; returns its identity if present.
    pub fn disconnect(&mut self, session_id: SessionId) -> Option<PlayerSession> {
        let player = self.sessions.remove(&session_id)?;
        self.online_characters.remove(&player.character_id);
        Some(player)
    }

    pub fn get(&self, session_id: SessionId) -> Option<&PlayerSession> {
        self.sessions.get(&session_id)
    }
}

#[cfg(test)]
mod tests {
    use super::{AdmissionError, PlayerSession, RegionSession, SessionId, MAX_PLAYERS_PER_REGION};
    use ash_data::{AccountId, CharacterId, ContentId};

    fn player(session: u128) -> PlayerSession {
        PlayerSession {
            session_id: SessionId(session),
            account_id: AccountId(session + 10_000),
            character_id: CharacterId(session + 20_000),
        }
    }

    #[test]
    fn admits_sixteen_players_and_rejects_the_seventeenth() {
        let mut region = RegionSession::new(ContentId(7));
        for id in 1..=MAX_PLAYERS_PER_REGION as u128 {
            region.admit(player(id)).unwrap();
        }
        assert_eq!(region.player_count(), 16);
        assert!(region.is_full());
        assert_eq!(
            region.admit(player(17)),
            Err(AdmissionError::RegionFull { capacity: 16 })
        );
        assert_eq!(region.player_count(), 16);
    }

    #[test]
    fn rejects_duplicate_session_ids_without_mutating_state() {
        let mut region = RegionSession::new(ContentId(7));
        region.admit(player(1)).unwrap();
        assert_eq!(
            region.admit(player(1)),
            Err(AdmissionError::DuplicateSession(SessionId(1)))
        );
        assert_eq!(region.player_count(), 1);
    }

    #[test]
    fn prevents_one_character_from_being_online_twice() {
        let mut region = RegionSession::new(ContentId(7));
        let first = player(1);
        region.admit(first).unwrap();
        let second = PlayerSession {
            session_id: SessionId(2),
            ..first
        };
        assert_eq!(
            region.admit(second),
            Err(AdmissionError::CharacterAlreadyOnline(first.character_id))
        );
        assert_eq!(region.player_count(), 1);
    }

    #[test]
    fn disconnect_releases_capacity_and_character_lock() {
        let mut region = RegionSession::with_capacity(ContentId(7), 1);
        let first = player(1);
        region.admit(first).unwrap();
        assert_eq!(region.disconnect(first.session_id), Some(first));
        assert_eq!(region.disconnect(first.session_id), None);
        let replacement = PlayerSession {
            session_id: SessionId(2),
            ..first
        };
        region.admit(replacement).unwrap();
        assert_eq!(region.player_count(), 1);
    }
}

/// Errors from the multi-region session directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryError {
    RegionAlreadyRegistered(ContentId),
    UnknownRegion(ContentId),
    RegionNotEmpty(ContentId),
    DuplicateSession(SessionId),
    CharacterAlreadyOnline(CharacterId),
    Admission(AdmissionError),
}

impl std::fmt::Display for DirectoryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "region directory error: {self:?}")
    }
}

impl std::error::Error for DirectoryError {}

/// Owns region admission registries and enforces identity uniqueness across regions.
///
/// Authentication remains the responsibility of the caller. Register a region
/// after its world instance is ready, then admit only authenticated players.
#[derive(Debug, Default)]
pub struct RegionDirectory {
    regions: HashMap<ContentId, RegionSession>,
    session_regions: HashMap<SessionId, ContentId>,
    online_characters: HashMap<CharacterId, SessionId>,
}

impl RegionDirectory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_region(&mut self, region_id: ContentId) -> Result<(), DirectoryError> {
        if self.regions.contains_key(&region_id) {
            return Err(DirectoryError::RegionAlreadyRegistered(region_id));
        }
        self.regions
            .insert(region_id, RegionSession::new(region_id));
        Ok(())
    }

    /// A region can only be removed after all its sessions have disconnected.
    pub fn unregister_region(&mut self, region_id: ContentId) -> Result<(), DirectoryError> {
        let region = self
            .regions
            .get(&region_id)
            .ok_or(DirectoryError::UnknownRegion(region_id))?;
        if region.player_count() != 0 {
            return Err(DirectoryError::RegionNotEmpty(region_id));
        }
        self.regions.remove(&region_id);
        Ok(())
    }

    pub fn admit(
        &mut self,
        region_id: ContentId,
        player: PlayerSession,
    ) -> Result<(), DirectoryError> {
        if !self.regions.contains_key(&region_id) {
            return Err(DirectoryError::UnknownRegion(region_id));
        }
        if self.session_regions.contains_key(&player.session_id) {
            return Err(DirectoryError::DuplicateSession(player.session_id));
        }
        if self.online_characters.contains_key(&player.character_id) {
            return Err(DirectoryError::CharacterAlreadyOnline(player.character_id));
        }

        self.regions
            .get_mut(&region_id)
            .expect("region existence checked above")
            .admit(player)
            .map_err(DirectoryError::Admission)?;
        self.session_regions.insert(player.session_id, region_id);
        self.online_characters
            .insert(player.character_id, player.session_id);
        Ok(())
    }

    /// Disconnects a session and releases its global identity reservation.
    pub fn disconnect(&mut self, session_id: SessionId) -> Option<(ContentId, PlayerSession)> {
        let region_id = *self.session_regions.get(&session_id)?;
        let player = self.regions.get_mut(&region_id)?.disconnect(session_id)?;
        self.session_regions.remove(&session_id);
        self.online_characters.remove(&player.character_id);
        Some((region_id, player))
    }

    pub fn player_count(&self, region_id: ContentId) -> Option<usize> {
        self.regions
            .get(&region_id)
            .map(RegionSession::player_count)
    }

    pub fn region_capacity(&self, region_id: ContentId) -> Option<usize> {
        self.regions.get(&region_id).map(RegionSession::capacity)
    }

    pub fn region_count(&self) -> usize {
        self.regions.len()
    }
}

#[cfg(test)]
mod directory_tests {
    use super::{DirectoryError, PlayerSession, RegionDirectory, SessionId};
    use ash_data::{AccountId, CharacterId, ContentId};

    fn player(session: u128) -> PlayerSession {
        PlayerSession {
            session_id: SessionId(session),
            account_id: AccountId(session + 1_000),
            character_id: CharacterId(session + 2_000),
        }
    }

    #[test]
    fn prevents_session_and_character_duplicates_across_regions() {
        let mut directory = RegionDirectory::new();
        let first_region = ContentId(1);
        let second_region = ContentId(2);
        directory.register_region(first_region).unwrap();
        directory.register_region(second_region).unwrap();
        let first = player(10);
        directory.admit(first_region, first).unwrap();

        assert_eq!(
            directory.admit(second_region, first),
            Err(DirectoryError::DuplicateSession(first.session_id))
        );
        let duplicate_character = PlayerSession {
            session_id: SessionId(11),
            ..first
        };
        assert_eq!(
            directory.admit(second_region, duplicate_character),
            Err(DirectoryError::CharacterAlreadyOnline(first.character_id))
        );
        assert_eq!(directory.player_count(first_region), Some(1));
        assert_eq!(directory.player_count(second_region), Some(0));
    }

    #[test]
    fn disconnect_releases_global_identity_for_another_region() {
        let mut directory = RegionDirectory::new();
        let first_region = ContentId(1);
        let second_region = ContentId(2);
        directory.register_region(first_region).unwrap();
        directory.register_region(second_region).unwrap();
        let first = player(10);
        directory.admit(first_region, first).unwrap();

        assert_eq!(
            directory.disconnect(first.session_id),
            Some((first_region, first))
        );
        let replacement = PlayerSession {
            session_id: SessionId(12),
            ..first
        };
        directory.admit(second_region, replacement).unwrap();
        assert_eq!(directory.player_count(first_region), Some(0));
        assert_eq!(directory.player_count(second_region), Some(1));
    }

    #[test]
    fn refuses_to_unregister_a_region_with_active_players() {
        let mut directory = RegionDirectory::new();
        let region_id = ContentId(3);
        directory.register_region(region_id).unwrap();
        directory.admit(region_id, player(1)).unwrap();

        assert_eq!(
            directory.unregister_region(region_id),
            Err(DirectoryError::RegionNotEmpty(region_id))
        );
        directory.disconnect(SessionId(1)).unwrap();
        directory.unregister_region(region_id).unwrap();
        assert_eq!(directory.region_count(), 0);
    }
}

/// Authenticated identity returned by a trusted credential verifier.
///
/// Constructing this value asserts that the credential has already been
/// verified by the server's configured authentication provider. Never build
/// it directly from client-supplied account or character identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedIdentity {
    account_id: AccountId,
    character_id: CharacterId,
}

impl VerifiedIdentity {
    pub fn from_verified_claims(account_id: AccountId, character_id: CharacterId) -> Self {
        Self {
            account_id,
            character_id,
        }
    }
}

/// Adapter boundary for an external account/token authentication provider.
/// Implementations must validate signature, issuer, audience, expiry, and
/// account-to-character ownership before returning an identity.
pub trait CredentialVerifier {
    type Error;

    fn verify(&self, credential: &str) -> Result<VerifiedIdentity, Self::Error>;
}

/// Process-local session ID allocator. Session IDs are ephemeral and must not
/// be persisted or treated as account/character identifiers.
#[derive(Debug, Default)]
pub struct SessionIdAllocator {
    next: AtomicU64,
}

impl SessionIdAllocator {
    pub const fn new() -> Self {
        Self {
            next: AtomicU64::new(1),
        }
    }

    pub fn allocate(&self) -> Option<SessionId> {
        self.next
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(1)
            })
            .ok()
            .map(|id| SessionId(u128::from(id)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionPhase {
    AwaitingHello,
    AwaitingAuthentication,
    Admitted(SessionId),
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeError {
    UnexpectedMessage,
    InvalidClientBuild,
    IncompatibleProtocol { client: u16, server: u16 },
    SessionIdExhausted,
    AuthenticationFailed,
    Admission(DirectoryError),
}

impl std::fmt::Display for HandshakeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "connection handshake error: {self:?}")
    }
}

impl std::error::Error for HandshakeError {}

/// Transport-independent handshake state for one accepted connection.
///
/// The transport adapter owns the credential bytes and should pass them only
/// to `authenticate`; this object never stores or logs credentials.
#[derive(Debug)]
pub struct ConnectionHandshake {
    region_id: ContentId,
    phase: ConnectionPhase,
}

impl ConnectionHandshake {
    pub const fn new(region_id: ContentId) -> Self {
        Self {
            region_id,
            phase: ConnectionPhase::AwaitingHello,
        }
    }

    pub const fn phase(&self) -> ConnectionPhase {
        self.phase
    }

    pub fn receive_hello(&mut self, hello: &ClientHello) -> Result<(), HandshakeError> {
        if self.phase != ConnectionPhase::AwaitingHello {
            return Err(HandshakeError::UnexpectedMessage);
        }
        // Keep build metadata bounded and suitable for logs/diagnostics. The
        // outer frame limit is much larger and must not be the semantic limit.
        if hello.client_build.is_empty()
            || hello.client_build.len() > 64
            || !hello
                .client_build
                .bytes()
                .all(|byte| byte.is_ascii_graphic())
        {
            self.phase = ConnectionPhase::Closed;
            return Err(HandshakeError::InvalidClientBuild);
        }
        match check_compatibility(hello.protocol_version, PROTOCOL_VERSION) {
            Compatibility::Compatible => {
                self.phase = ConnectionPhase::AwaitingAuthentication;
                Ok(())
            }
            Compatibility::Reject { client, server } => {
                self.phase = ConnectionPhase::Closed;
                Err(HandshakeError::IncompatibleProtocol { client, server })
            }
        }
    }

    /// Verifies a credential without acquiring the shared session-directory lock.
    ///
    /// The returned identity may be passed to `admit_verified` once verification
    /// succeeds. Implementations of `CredentialVerifier` should perform bounded,
    /// local verification; remote identity-provider I/O belongs outside this
    /// synchronous interface.
    pub fn verify_credential<V: CredentialVerifier>(
        &mut self,
        credential: &str,
        verifier: &V,
    ) -> Result<VerifiedIdentity, HandshakeError> {
        if self.phase != ConnectionPhase::AwaitingAuthentication {
            return Err(HandshakeError::UnexpectedMessage);
        }

        match verifier.verify(credential) {
            Ok(identity) => Ok(identity),
            Err(_) => {
                self.phase = ConnectionPhase::Closed;
                Err(HandshakeError::AuthenticationFailed)
            }
        }
    }

    /// Admits an identity that has already passed credential verification.
    ///
    /// Callers should keep the directory lock limited to this admission step,
    /// rather than holding it while executing credential verification.
    pub fn admit_verified(
        &mut self,
        identity: VerifiedIdentity,
        ids: &SessionIdAllocator,
        directory: &mut RegionDirectory,
    ) -> Result<SessionId, HandshakeError> {
        if self.phase != ConnectionPhase::AwaitingAuthentication {
            return Err(HandshakeError::UnexpectedMessage);
        }

        let session_id = match ids.allocate() {
            Some(id) => id,
            None => {
                self.phase = ConnectionPhase::Closed;
                return Err(HandshakeError::SessionIdExhausted);
            }
        };
        let player = PlayerSession {
            session_id,
            account_id: identity.account_id,
            character_id: identity.character_id,
        };
        if let Err(error) = directory.admit(self.region_id, player) {
            self.phase = ConnectionPhase::Closed;
            return Err(HandshakeError::Admission(error));
        }

        self.phase = ConnectionPhase::Admitted(session_id);
        Ok(session_id)
    }

    /// Convenience method for callers that already own the directory exclusively.
    /// Network transports should call `verify_credential` before locking the
    /// directory, then call `admit_verified` while holding the lock.
    pub fn authenticate<V: CredentialVerifier>(
        &mut self,
        credential: &str,
        verifier: &V,
        ids: &SessionIdAllocator,
        directory: &mut RegionDirectory,
    ) -> Result<SessionId, HandshakeError> {
        let identity = self.verify_credential(credential, verifier)?;
        self.admit_verified(identity, ids, directory)
    }

    /// Marks the connection closed. The caller must also disconnect the
    /// returned session from the directory when this handshake was admitted.
    pub fn close(&mut self, directory: &mut RegionDirectory) -> Option<PlayerSession> {
        let session_id = match self.phase {
            ConnectionPhase::Admitted(id) => id,
            _ => {
                self.phase = ConnectionPhase::Closed;
                return None;
            }
        };
        self.phase = ConnectionPhase::Closed;
        directory.disconnect(session_id).map(|(_, player)| player)
    }
}

#[cfg(test)]
mod handshake_tests {
    use super::{
        ConnectionHandshake, ConnectionPhase, CredentialVerifier, HandshakeError, RegionDirectory,
        SessionIdAllocator, VerifiedIdentity,
    };
    use ash_data::{AccountId, CharacterId, ContentId};
    use ash_protocol::{ClientHello, PROTOCOL_VERSION};

    struct TestVerifier;

    impl CredentialVerifier for TestVerifier {
        type Error = ();

        fn verify(&self, credential: &str) -> Result<VerifiedIdentity, Self::Error> {
            if credential != "valid-test-credential" {
                return Err(());
            }
            Ok(VerifiedIdentity::from_verified_claims(
                AccountId(1),
                CharacterId(2),
            ))
        }
    }

    fn hello(version: u16) -> ClientHello {
        ClientHello {
            protocol_version: version,
            client_build: "test".to_owned(),
        }
    }

    #[test]
    fn handshake_requires_compatible_hello_before_authentication() {
        let mut connection = ConnectionHandshake::new(ContentId(9));
        let mut directory = RegionDirectory::new();
        directory.register_region(ContentId(9)).unwrap();
        let ids = SessionIdAllocator::new();

        assert_eq!(
            connection.authenticate("valid-test-credential", &TestVerifier, &ids, &mut directory),
            Err(HandshakeError::UnexpectedMessage)
        );
        assert_eq!(connection.phase(), ConnectionPhase::AwaitingHello);
        connection.receive_hello(&hello(PROTOCOL_VERSION)).unwrap();
        assert_eq!(connection.phase(), ConnectionPhase::AwaitingAuthentication);
    }

    #[test]
    fn invalid_client_build_closes_connection() {
        for client_build in ["", "build with spaces", &"x".repeat(65)] {
            let mut connection = ConnectionHandshake::new(ContentId(9));
            let hello = ClientHello {
                protocol_version: PROTOCOL_VERSION,
                client_build: client_build.to_owned(),
            };
            assert_eq!(
                connection.receive_hello(&hello),
                Err(HandshakeError::InvalidClientBuild)
            );
            assert_eq!(connection.phase(), ConnectionPhase::Closed);
        }
    }

    #[test]
    fn incompatible_protocol_closes_connection() {
        let mut connection = ConnectionHandshake::new(ContentId(9));
        assert_eq!(
            connection.receive_hello(&hello(PROTOCOL_VERSION + 1)),
            Err(HandshakeError::IncompatibleProtocol {
                client: PROTOCOL_VERSION + 1,
                server: PROTOCOL_VERSION,
            })
        );
        assert_eq!(connection.phase(), ConnectionPhase::Closed);
    }

    #[test]
    fn verified_identity_is_admitted_with_server_allocated_session() {
        let mut connection = ConnectionHandshake::new(ContentId(9));
        let mut directory = RegionDirectory::new();
        directory.register_region(ContentId(9)).unwrap();
        let ids = SessionIdAllocator::new();
        connection.receive_hello(&hello(PROTOCOL_VERSION)).unwrap();

        let session = connection
            .authenticate("valid-test-credential", &TestVerifier, &ids, &mut directory)
            .unwrap();
        assert_eq!(session.0, 1);
        assert_eq!(connection.phase(), ConnectionPhase::Admitted(session));
        assert_eq!(directory.player_count(ContentId(9)), Some(1));
    }

    #[test]
    fn failed_authentication_closes_without_admitting_player() {
        let mut connection = ConnectionHandshake::new(ContentId(9));
        let mut directory = RegionDirectory::new();
        directory.register_region(ContentId(9)).unwrap();
        connection.receive_hello(&hello(PROTOCOL_VERSION)).unwrap();

        assert_eq!(
            connection.authenticate(
                "invalid",
                &TestVerifier,
                &SessionIdAllocator::new(),
                &mut directory
            ),
            Err(HandshakeError::AuthenticationFailed)
        );
        assert_eq!(connection.phase(), ConnectionPhase::Closed);
        assert_eq!(directory.player_count(ContentId(9)), Some(0));
    }

    #[test]
    fn split_verification_and_admission_preserve_handshake_state() {
        let mut connection = ConnectionHandshake::new(ContentId(9));
        let mut directory = RegionDirectory::new();
        directory.register_region(ContentId(9)).unwrap();
        let ids = SessionIdAllocator::new();
        connection.receive_hello(&hello(PROTOCOL_VERSION)).unwrap();

        let identity = connection
            .verify_credential("valid-test-credential", &TestVerifier)
            .unwrap();
        assert_eq!(connection.phase(), ConnectionPhase::AwaitingAuthentication);
        assert_eq!(directory.player_count(ContentId(9)), Some(0));

        let session = connection
            .admit_verified(identity, &ids, &mut directory)
            .unwrap();
        assert_eq!(session.0, 1);
        assert_eq!(connection.phase(), ConnectionPhase::Admitted(session));
        assert_eq!(directory.player_count(ContentId(9)), Some(1));
    }

    #[test]
    fn failed_admission_after_verification_closes_connection() {
        let mut connection = ConnectionHandshake::new(ContentId(404));
        let mut directory = RegionDirectory::new();
        let ids = SessionIdAllocator::new();
        connection.receive_hello(&hello(PROTOCOL_VERSION)).unwrap();

        let identity = connection
            .verify_credential("valid-test-credential", &TestVerifier)
            .unwrap();
        assert_eq!(
            connection.admit_verified(identity, &ids, &mut directory),
            Err(HandshakeError::Admission(
                super::DirectoryError::UnknownRegion(ContentId(404))
            ))
        );
        assert_eq!(connection.phase(), ConnectionPhase::Closed);
        assert_eq!(directory.region_count(), 0);
    }

    #[test]
    fn closing_admitted_connection_releases_directory_slot() {
        let mut connection = ConnectionHandshake::new(ContentId(9));
        let mut directory = RegionDirectory::new();
        directory.register_region(ContentId(9)).unwrap();
        connection.receive_hello(&hello(PROTOCOL_VERSION)).unwrap();
        let session = connection
            .authenticate(
                "valid-test-credential",
                &TestVerifier,
                &SessionIdAllocator::new(),
                &mut directory,
            )
            .unwrap();

        assert!(connection.close(&mut directory).is_some());
        assert_eq!(connection.phase(), ConnectionPhase::Closed);
        assert_eq!(directory.player_count(ContentId(9)), Some(0));
        assert!(directory.disconnect(session).is_none());
    }
}

pub mod transport;
