//! Firebase UID to Ashenvale account/character ownership boundary.
//!
//! Token signature and Firebase claim validation happen before this module is
//! called. This module only resolves a validated Firebase UID against an
//! authoritative account/character store; it never trusts client account IDs.

use ash_data::{AccountId, CharacterId};
use crate::VerifiedIdentity;

/// Result of an authoritative lookup in the account/character store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnershipLookup {
    /// The Firebase UID has no Ashenvale account.
    UnknownFirebaseUser,
    /// The account exists, but does not own the requested character.
    CharacterNotOwned { account_id: AccountId },
    /// The account owns the requested character.
    Owned { account_id: AccountId },
}

/// Persistence adapter required by the Firebase authentication verifier.
///
/// Implementations must perform the UID-to-account lookup and character
/// ownership check atomically or against a consistent snapshot. They must not
/// derive IDs from the UID or accept an account ID supplied by the client.
pub trait AccountCharacterResolver {
    type Error;

    fn resolve(
        &self,
        firebase_uid: &str,
        character_id: CharacterId,
    ) -> Result<OwnershipLookup, Self::Error>;
}

/// Fail-closed errors produced while resolving an authenticated Firebase user.
#[derive(Debug, PartialEq, Eq)]
pub enum IdentityResolutionError<E> {
    InvalidFirebaseUid,
    UnknownFirebaseUser,
    CharacterNotOwned,
    Store(E),
}

/// Resolve a validated Firebase UID and requested character to a trusted
/// Ashenvale identity. Call only after cryptographic Firebase ID-token
/// verification and issuer/audience/time-claim validation have succeeded.
pub fn resolve_firebase_identity<R: AccountCharacterResolver>(
    firebase_uid: &str,
    character_id: CharacterId,
    resolver: &R,
) -> Result<VerifiedIdentity, IdentityResolutionError<R::Error>> {
    if firebase_uid.is_empty()
        || firebase_uid.len() > 128
        || firebase_uid.chars().any(char::is_control)
    {
        return Err(IdentityResolutionError::InvalidFirebaseUid);
    }

    match resolver
        .resolve(firebase_uid, character_id)
        .map_err(IdentityResolutionError::Store)?
    {
        OwnershipLookup::UnknownFirebaseUser => {
            Err(IdentityResolutionError::UnknownFirebaseUser)
        }
        OwnershipLookup::CharacterNotOwned { .. } => {
            Err(IdentityResolutionError::CharacterNotOwned)
        }
        OwnershipLookup::Owned { account_id } => {
            Ok(VerifiedIdentity::from_verified_claims(account_id, character_id))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        resolve_firebase_identity, AccountCharacterResolver, IdentityResolutionError,
        OwnershipLookup,
    };
    use crate::VerifiedIdentity;
    use ash_data::{AccountId, CharacterId};
    use std::cell::Cell;

    struct TestResolver {
        lookup: OwnershipLookup,
        calls: Cell<usize>,
    }

    impl AccountCharacterResolver for TestResolver {
        type Error = &'static str;

        fn resolve(
            &self,
            firebase_uid: &str,
            character_id: CharacterId,
        ) -> Result<OwnershipLookup, Self::Error> {
            assert_eq!(firebase_uid, "firebase-user-123");
            assert_eq!(character_id, CharacterId(42));
            self.calls.set(self.calls.get() + 1);
            Ok(self.lookup)
        }
    }

    fn resolver(lookup: OwnershipLookup) -> TestResolver {
        TestResolver {
            lookup,
            calls: Cell::new(0),
        }
    }

    #[test]
    fn resolves_only_server_owned_account_and_requested_character() {
        let store = resolver(OwnershipLookup::Owned {
            account_id: AccountId(7),
        });
        let identity = resolve_firebase_identity("firebase-user-123", CharacterId(42), &store)
            .expect("owned character resolves");
        assert_eq!(
            identity,
            VerifiedIdentity::from_verified_claims(AccountId(7), CharacterId(42))
        );
        assert_eq!(store.calls.get(), 1);
    }

    #[test]
    fn rejects_unknown_firebase_users() {
        let store = resolver(OwnershipLookup::UnknownFirebaseUser);
        assert_eq!(
            resolve_firebase_identity("firebase-user-123", CharacterId(42), &store),
            Err(IdentityResolutionError::UnknownFirebaseUser)
        );
    }

    #[test]
    fn rejects_characters_not_owned_by_the_account() {
        let store = resolver(OwnershipLookup::CharacterNotOwned {
            account_id: AccountId(7),
        });
        assert_eq!(
            resolve_firebase_identity("firebase-user-123", CharacterId(42), &store),
            Err(IdentityResolutionError::CharacterNotOwned)
        );
    }

    #[test]
    fn rejects_invalid_uids_before_accessing_the_store() {
        let store = resolver(OwnershipLookup::UnknownFirebaseUser);
        for uid in ["", &"x".repeat(129), "bad\nuid"] {
            assert_eq!(
                resolve_firebase_identity(uid, CharacterId(42), &store),
                Err(IdentityResolutionError::InvalidFirebaseUid)
            );
        }
        assert_eq!(store.calls.get(), 0);
    }

    #[test]
    fn fails_closed_when_the_ownership_store_is_unavailable() {
        struct FailedStore;
        impl AccountCharacterResolver for FailedStore {
            type Error = &'static str;
            fn resolve(
                &self,
                _: &str,
                _: CharacterId,
            ) -> Result<OwnershipLookup, Self::Error> {
                Err("database unavailable")
            }
        }

        assert_eq!(
            resolve_firebase_identity("firebase-user-123", CharacterId(42), &FailedStore),
            Err(IdentityResolutionError::Store("database unavailable"))
        );
    }
}
