//! Persistent content identity types. These are distinct from runtime EntityId handles.

macro_rules! stable_id {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u128);
    };
}

stable_id!(AccountId);
stable_id!(CharacterId);
stable_id!(ServerId);
stable_id!(ItemInstanceId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentId(pub u64);

#[cfg(test)]
mod tests {
    use super::{AccountId, CharacterId, ContentId};

    #[test]
    fn stable_ids_are_type_distinct_and_value_based() {
        assert_eq!(AccountId(42), AccountId(42));
        assert_ne!(AccountId(42).0, CharacterId(42).0);
        assert_eq!(ContentId(7), ContentId(7));
    }
}
