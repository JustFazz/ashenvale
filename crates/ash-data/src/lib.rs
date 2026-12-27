//! Persistent content identity types and validated world definitions.

mod asset;
mod region;

pub use asset::{RegionAsset, RegionAssetError, REGION_ASSET_FORMAT, REGION_ASSET_VERSION};
pub use region::{RegionDefinition, RegionError, SpawnDefinition, SpawnKind, TileId};

macro_rules! stable_id {
    ($name:ident) => {
        #[derive(
            Debug,
            Clone,
            Copy,
            PartialEq,
            Eq,
            Hash,
            PartialOrd,
            Ord,
            serde::Serialize,
            serde::Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u128);
    };
}

stable_id!(AccountId);
stable_id!(CharacterId);
stable_id!(ServerId);
stable_id!(ItemInstanceId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct ContentId(pub u64);

#[cfg(test)]
mod tests {
    use super::{AccountId, CharacterId, ContentId};
    use std::any::TypeId;

    #[test]
    fn stable_ids_are_type_distinct_and_value_based() {
        assert_eq!(AccountId(42), AccountId(42));
        assert_ne!(TypeId::of::<AccountId>(), TypeId::of::<CharacterId>());
        assert_eq!(ContentId(7), ContentId(7));
    }
}
