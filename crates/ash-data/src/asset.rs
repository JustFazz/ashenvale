//! Versioned, human-editable region asset envelope.

use crate::{RegionDefinition, RegionError};
use serde::{Deserialize, Serialize};

/// Stable format discriminator used to reject unrelated JSON documents.
pub const REGION_ASSET_FORMAT: &str = "ashenvale.region";
/// Increment when the serialized region contract changes incompatibly.
pub const REGION_ASSET_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionAsset {
    pub format: String,
    pub version: u32,
    pub region: RegionDefinition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionAssetError {
    Json(String),
    UnsupportedFormat(String),
    UnsupportedVersion(u32),
    InvalidRegion(RegionError),
}

impl std::fmt::Display for RegionAssetError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(message) => write!(formatter, "invalid region JSON: {message}"),
            Self::UnsupportedFormat(format) => {
                write!(formatter, "unsupported region asset format: {format}")
            }
            Self::UnsupportedVersion(version) => {
                write!(formatter, "unsupported region asset version: {version}")
            }
            Self::InvalidRegion(error) => write!(formatter, "invalid region: {error:?}"),
        }
    }
}

impl std::error::Error for RegionAssetError {}

impl RegionAsset {
    pub fn new(region: RegionDefinition) -> Result<Self, RegionAssetError> {
        region.validate().map_err(RegionAssetError::InvalidRegion)?;
        Ok(Self {
            format: REGION_ASSET_FORMAT.to_owned(),
            version: REGION_ASSET_VERSION,
            region,
        })
    }

    /// Decode and validate an asset before exposing its region definition.
    pub fn from_json(source: &str) -> Result<Self, RegionAssetError> {
        let asset: Self = serde_json::from_str(source)
            .map_err(|error| RegionAssetError::Json(error.to_string()))?;
        asset.validate()?;
        Ok(asset)
    }

    /// Encode a validated asset as pretty JSON suitable for source control.
    pub fn to_json_pretty(&self) -> Result<String, RegionAssetError> {
        self.validate()?;
        serde_json::to_string_pretty(self)
            .map_err(|error| RegionAssetError::Json(error.to_string()))
    }

    pub fn validate(&self) -> Result<(), RegionAssetError> {
        if self.format != REGION_ASSET_FORMAT {
            return Err(RegionAssetError::UnsupportedFormat(self.format.clone()));
        }
        if self.version != REGION_ASSET_VERSION {
            return Err(RegionAssetError::UnsupportedVersion(self.version));
        }
        self.region
            .validate()
            .map_err(RegionAssetError::InvalidRegion)
    }
}

#[cfg(test)]
mod tests {
    use super::{RegionAsset, RegionAssetError, REGION_ASSET_FORMAT, REGION_ASSET_VERSION};
    use crate::{ContentId, RegionError, SpawnDefinition, SpawnKind, TileId};

    fn sample_region() -> crate::RegionDefinition {
        crate::RegionDefinition {
            id: ContentId(100),
            width: 2,
            height: 2,
            tile_size: 64,
            tiles: vec![TileId(1), TileId(1), TileId(2), TileId(2)],
            blocked: vec![false, true, false, false],
            spawns: vec![SpawnDefinition {
                id: ContentId(200),
                kind: SpawnKind::Enemy,
                x: 1,
                y: 1,
            }],
        }
    }

    #[test]
    fn json_round_trip_preserves_region() {
        let original = RegionAsset::new(sample_region()).unwrap();
        let json = original.to_json_pretty().unwrap();
        let decoded = RegionAsset::from_json(&json).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn rejects_unsupported_schema_version() {
        let json = format!(
            r#"{{"format":"{}","version":{},"region":{{}}}}"#,
            REGION_ASSET_FORMAT,
            REGION_ASSET_VERSION + 1
        );
        assert_eq!(
            RegionAsset::from_json(&json),
            Err(RegionAssetError::UnsupportedVersion(
                REGION_ASSET_VERSION + 1
            ))
        );
    }

    #[test]
    fn rejects_unknown_fields_instead_of_silently_ignoring_them() {
        let json = r#"{"format":"ashenvale.region","version":1,"region":{},"future_field":true}"#;
        assert!(matches!(
            RegionAsset::from_json(json),
            Err(RegionAssetError::Json(_))
        ));
    }

    #[test]
    fn validates_region_after_decoding() {
        let mut asset = RegionAsset::new(sample_region()).unwrap();
        asset.region.tiles.pop();
        let json = serde_json::to_string(&asset).unwrap();
        assert_eq!(
            RegionAsset::from_json(&json),
            Err(RegionAssetError::InvalidRegion(
                RegionError::TileCountMismatch {
                    expected: 4,
                    actual: 3
                }
            ))
        );
    }

    #[test]
    fn rejects_wrong_format_identifier() {
        let mut asset = RegionAsset::new(sample_region()).unwrap();
        asset.format = "other.format".to_owned();
        let json = serde_json::to_string(&asset).unwrap();
        assert_eq!(
            RegionAsset::from_json(&json),
            Err(RegionAssetError::UnsupportedFormat(
                "other.format".to_owned()
            ))
        );
    }
}
