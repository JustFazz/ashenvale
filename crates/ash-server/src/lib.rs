//! Server-side region session admission primitives.
//!
//! This module is transport-agnostic: a future network handler should call
//! `RegionSession::admit` only after authentication and character validation.

use ash_data::{AccountId, CharacterId, ContentId};
use std::collections::{BTreeMap, BTreeSet};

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
