//! Static region layout definitions and validation.

use crate::ContentId;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpawnKind { Player, Enemy, Npc }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnDefinition {
    pub id: ContentId,
    pub kind: SpawnKind,
    pub x: u16,
    pub y: u16,
}

/// Immutable region content. Tiles are row-major: x + y * width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionDefinition {
    pub id: ContentId,
    pub width: u16,
    pub height: u16,
    pub tile_size: u16,
    pub tiles: Vec<TileId>,
    pub spawns: Vec<SpawnDefinition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionError {
    ZeroDimension,
    ZeroTileSize,
    TileCountMismatch { expected: usize, actual: usize },
    DuplicateSpawnId(ContentId),
    SpawnOutOfBounds { spawn_id: ContentId, x: u16, y: u16 },
}

impl RegionDefinition {
    pub fn validate(&self) -> Result<(), RegionError> {
        if self.width == 0 || self.height == 0 { return Err(RegionError::ZeroDimension); }
        if self.tile_size == 0 { return Err(RegionError::ZeroTileSize); }
        let expected = usize::from(self.width) * usize::from(self.height);
        if self.tiles.len() != expected {
            return Err(RegionError::TileCountMismatch { expected, actual: self.tiles.len() });
        }
        let mut spawn_ids = HashSet::with_capacity(self.spawns.len());
        for spawn in &self.spawns {
            if !spawn_ids.insert(spawn.id) { return Err(RegionError::DuplicateSpawnId(spawn.id)); }
            if spawn.x >= self.width || spawn.y >= self.height {
                return Err(RegionError::SpawnOutOfBounds { spawn_id: spawn.id, x: spawn.x, y: spawn.y });
            }
        }
        Ok(())
    }

    /// Returns None for coordinates outside the region.
    pub fn tile_at(&self, x: u16, y: u16) -> Option<TileId> {
        if x >= self.width || y >= self.height { return None; }
        self.tiles.get(usize::from(x) + usize::from(y) * usize::from(self.width)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::{RegionDefinition, RegionError, SpawnDefinition, SpawnKind, TileId};
    use crate::ContentId;

    fn sample_region() -> RegionDefinition {
        RegionDefinition {
            id: ContentId(100), width: 3, height: 2, tile_size: 64,
            tiles: vec![TileId(1), TileId(1), TileId(2), TileId(2), TileId(3), TileId(3)],
            spawns: vec![SpawnDefinition { id: ContentId(200), kind: SpawnKind::Player, x: 1, y: 1 }],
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
    fn rejects_tile_count_mismatch() {
        let mut region = sample_region();
        region.tiles.pop();
        assert_eq!(region.validate(), Err(RegionError::TileCountMismatch { expected: 6, actual: 5 }));
    }

    #[test]
    fn rejects_duplicate_spawn_ids() {
        let mut region = sample_region();
        region.spawns.push(region.spawns[0]);
        assert_eq!(region.validate(), Err(RegionError::DuplicateSpawnId(ContentId(200))));
    }

    #[test]
    fn rejects_spawn_outside_region() {
        let mut region = sample_region();
        region.spawns[0].x = region.width;
        assert_eq!(region.validate(), Err(RegionError::SpawnOutOfBounds {
            spawn_id: ContentId(200), x: 3, y: 1
        }));
    }
}
