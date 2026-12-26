//! Static region layout definitions and validation.

use crate::ContentId;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TileId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpawnKind {
    Player,
    Enemy,
    Npc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnDefinition {
    pub id: ContentId,
    pub kind: SpawnKind,
    pub x: u16,
    pub y: u16,
}

/// Immutable region content. Tiles and collision flags are row-major:
/// index = x + y * width.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionDefinition {
    pub id: ContentId,
    pub width: u16,
    pub height: u16,
    pub tile_size: u16,
    pub tiles: Vec<TileId>,
    /// One flag per tile. True means movement is blocked.
    pub blocked: Vec<bool>,
    pub spawns: Vec<SpawnDefinition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionError {
    ZeroDimension,
    ZeroTileSize,
    TileCountMismatch { expected: usize, actual: usize },
    CollisionCountMismatch { expected: usize, actual: usize },
    DuplicateSpawnId(ContentId),
    SpawnOutOfBounds { spawn_id: ContentId, x: u16, y: u16 },
}

impl RegionDefinition {
    /// Validates structural invariants before a region enters the content cache.
    pub fn validate(&self) -> Result<(), RegionError> {
        if self.width == 0 || self.height == 0 {
            return Err(RegionError::ZeroDimension);
        }
        if self.tile_size == 0 {
            return Err(RegionError::ZeroTileSize);
        }

        let expected = usize::from(self.width) * usize::from(self.height);
        if self.tiles.len() != expected {
            return Err(RegionError::TileCountMismatch {
                expected,
                actual: self.tiles.len(),
            });
        }
        if self.blocked.len() != expected {
            return Err(RegionError::CollisionCountMismatch {
                expected,
                actual: self.blocked.len(),
            });
        }

        let mut spawn_ids = HashSet::with_capacity(self.spawns.len());
        for spawn in &self.spawns {
            if !spawn_ids.insert(spawn.id) {
                return Err(RegionError::DuplicateSpawnId(spawn.id));
            }
            if spawn.x >= self.width || spawn.y >= self.height {
                return Err(RegionError::SpawnOutOfBounds {
                    spawn_id: spawn.id,
                    x: spawn.x,
                    y: spawn.y,
                });
            }
        }
        Ok(())
    }

    /// Returns the tile at a coordinate, or None outside the region.
    pub fn tile_at(&self, x: u16, y: u16) -> Option<TileId> {
        let index = self.index(x, y)?;
        self.tiles.get(index).copied()
    }

    /// Returns whether movement is blocked, or None outside the region.
    pub fn is_blocked(&self, x: u16, y: u16) -> Option<bool> {
        let index = self.index(x, y)?;
        self.blocked.get(index).copied()
    }

    fn index(&self, x: u16, y: u16) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(usize::from(x) + usize::from(y) * usize::from(self.width))
    }
}

#[cfg(test)]
mod tests {
    use super::{RegionDefinition, RegionError, SpawnDefinition, SpawnKind, TileId};
    use crate::ContentId;

    fn sample_region() -> RegionDefinition {
        RegionDefinition {
            id: ContentId(100),
            width: 3,
            height: 2,
            tile_size: 64,
            tiles: vec![
                TileId(1),
                TileId(1),
                TileId(2),
                TileId(2),
                TileId(3),
                TileId(3),
            ],
            blocked: vec![false, false, true, false, true, false],
            spawns: vec![SpawnDefinition {
                id: ContentId(200),
                kind: SpawnKind::Player,
                x: 1,
                y: 1,
            }],
        }
    }

    #[test]
    fn valid_region_and_row_major_tile_lookup() {
        let region = sample_region();
        assert_eq!(region.validate(), Ok(()));
        assert_eq!(region.tile_at(0, 1), Some(TileId(2)));
        assert_eq!(region.tile_at(2, 1), Some(TileId(3)));
        assert_eq!(region.tile_at(3, 1), None);
    }

    #[test]
    fn collision_lookup_uses_same_row_major_coordinates() {
        let region = sample_region();
        assert_eq!(region.is_blocked(2, 0), Some(true));
        assert_eq!(region.is_blocked(1, 1), Some(true));
        assert_eq!(region.is_blocked(0, 1), Some(false));
        assert_eq!(region.is_blocked(3, 1), None);
    }

    #[test]
    fn rejects_tile_count_mismatch() {
        let mut region = sample_region();
        region.tiles.pop();
        assert_eq!(
            region.validate(),
            Err(RegionError::TileCountMismatch {
                expected: 6,
                actual: 5
            })
        );
    }

    #[test]
    fn rejects_collision_count_mismatch() {
        let mut region = sample_region();
        region.blocked.pop();
        assert_eq!(
            region.validate(),
            Err(RegionError::CollisionCountMismatch {
                expected: 6,
                actual: 5
            })
        );
    }

    #[test]
    fn rejects_duplicate_spawn_ids() {
        let mut region = sample_region();
        region.spawns.push(region.spawns[0]);
        assert_eq!(
            region.validate(),
            Err(RegionError::DuplicateSpawnId(ContentId(200)))
        );
    }

    #[test]
    fn rejects_spawn_outside_region() {
        let mut region = sample_region();
        region.spawns[0].x = region.width;
        assert_eq!(
            region.validate(),
            Err(RegionError::SpawnOutOfBounds {
                spawn_id: ContentId(200),
                x: 3,
                y: 1
            })
        );
    }
}
