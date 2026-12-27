use ash_data::{RegionAsset, RegionAssetError, RegionDefinition, SpawnKind};

use crate::{Entity, EntityStore, SimVec2};

#[derive(Debug, Clone)]
struct CollisionGrid {
    width: u16,
    height: u16,
    tile_size_milli: i64,
    blocked: Vec<bool>,
}

impl CollisionGrid {
    fn from_region(region: &RegionDefinition) -> Self {
        Self {
            width: region.width,
            height: region.height,
            tile_size_milli: i64::from(region.tile_size) * 1_000,
            blocked: region.blocked.clone(),
        }
    }

    fn blocked_at(&self, x: i32, y: i32) -> bool {
        let tile_x = i64::from(x).div_euclid(self.tile_size_milli);
        let tile_y = i64::from(y).div_euclid(self.tile_size_milli);
        if tile_x < 0
            || tile_y < 0
            || tile_x >= i64::from(self.width)
            || tile_y >= i64::from(self.height)
        {
            return true;
        }
        let index = tile_x as usize + tile_y as usize * usize::from(self.width);
        self.blocked.get(index).copied().unwrap_or(true)
    }

    fn blocks_x(&self, position: SimVec2, destination_x: i32) -> bool {
        let start = i64::from(position.x).div_euclid(self.tile_size_milli);
        let end = i64::from(destination_x).div_euclid(self.tile_size_milli);
        let y = position.y;
        if end >= start {
            (start..=end).any(|tile_x| {
                let sample_x = tile_x * self.tile_size_milli;
                self.blocked_at(
                    sample_x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                    y,
                )
            })
        } else {
            (end..=start).any(|tile_x| {
                let sample_x = tile_x * self.tile_size_milli;
                self.blocked_at(
                    sample_x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                    y,
                )
            })
        }
    }

    fn next_path_waypoint(&self, from: SimVec2, to: SimVec2) -> Option<SimVec2> {
        use std::collections::VecDeque;

        let tile_of = |position: SimVec2| {
            (
                i64::from(position.x).div_euclid(self.tile_size_milli),
                i64::from(position.y).div_euclid(self.tile_size_milli),
            )
        };
        let (start_x, start_y) = tile_of(from);
        let (goal_x, goal_y) = tile_of(to);
        let in_bounds = |x: i64, y: i64| {
            x >= 0 && y >= 0 && x < i64::from(self.width) && y < i64::from(self.height)
        };
        if !in_bounds(start_x, start_y)
            || !in_bounds(goal_x, goal_y)
            || self.blocked_at(from.x, from.y)
            || self.blocked_at(to.x, to.y)
        {
            return None;
        }
        if start_x == goal_x && start_y == goal_y {
            return Some(to);
        }

        let width = usize::from(self.width);
        let count = width * usize::from(self.height);
        let index = |x: i64, y: i64| y as usize * width + x as usize;
        let start = index(start_x, start_y);
        let goal = index(goal_x, goal_y);
        let mut parents = vec![usize::MAX; count];
        let mut queue = VecDeque::new();
        parents[start] = start;
        queue.push_back(start);

        // Stable neighbor order makes equal-length route selection deterministic.
        const DIRECTIONS: [(i64, i64); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        while let Some(current) = queue.pop_front() {
            if current == goal {
                break;
            }
            let x = (current % width) as i64;
            let y = (current / width) as i64;
            for (dx, dy) in DIRECTIONS {
                let next_x = x + dx;
                let next_y = y + dy;
                if !in_bounds(next_x, next_y) {
                    continue;
                }
                let next = index(next_x, next_y);
                if parents[next] != usize::MAX {
                    continue;
                }
                let sample_x = (next_x * self.tile_size_milli + self.tile_size_milli / 2)
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                    as i32;
                let sample_y = (next_y * self.tile_size_milli + self.tile_size_milli / 2)
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                    as i32;
                if self.blocked_at(sample_x, sample_y) {
                    continue;
                }
                parents[next] = current;
                queue.push_back(next);
            }
        }

        if parents[goal] == usize::MAX {
            return None;
        }
        let mut first = goal;
        while parents[first] != start {
            first = parents[first];
        }
        let x = (first % width) as i64;
        let y = (first / width) as i64;
        Some(SimVec2::new(
            (x * self.tile_size_milli + self.tile_size_milli / 2)
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            (y * self.tile_size_milli + self.tile_size_milli / 2)
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        ))
    }

    fn blocks_y(&self, position: SimVec2, destination_y: i32) -> bool {
        let start = i64::from(position.y).div_euclid(self.tile_size_milli);
        let end = i64::from(destination_y).div_euclid(self.tile_size_milli);
        let x = position.x;
        if end >= start {
            (start..=end).any(|tile_y| {
                let sample_y = tile_y * self.tile_size_milli;
                self.blocked_at(
                    x,
                    sample_y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                )
            })
        } else {
            (end..=start).any(|tile_y| {
                let sample_y = tile_y * self.tile_size_milli;
                self.blocked_at(
                    x,
                    sample_y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                )
            })
        }
    }
}

/// Minimal authoritative simulation world. One call to tick advances exactly one simulation tick.
#[derive(Debug, Default)]
pub struct World {
    tick: u64,
    entities: EntityStore,
    collision: Option<CollisionGrid>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs a validated region and instantiates its authored spawn markers.
    ///
    /// Call once for a fresh world. Repeated calls intentionally add another set of
    /// runtime entities; region/session lifecycle owns clearing the previous world.
    pub fn load_region(
        &mut self,
        asset: &RegionAsset,
    ) -> Result<Vec<crate::EntityId>, RegionAssetError> {
        asset.validate()?;
        self.set_region(&asset.region)
            .map_err(RegionAssetError::InvalidRegion)?;

        let tile_size_milli = i64::from(asset.region.tile_size) * 1_000;
        let mut spawned = Vec::with_capacity(asset.region.spawns.len());
        for marker in &asset.region.spawns {
            let position = SimVec2::new(
                (i64::from(marker.x) * tile_size_milli + tile_size_milli / 2) as i32,
                (i64::from(marker.y) * tile_size_milli + tile_size_milli / 2) as i32,
            );
            let (health, faction) = match marker.kind {
                SpawnKind::Player => (100, 1),
                SpawnKind::Enemy => (45, 2),
                SpawnKind::Npc => (100, 0),
            };
            let mut entity = crate::Entity::new(position, SimVec2::ZERO, health);
            entity.faction = faction;
            spawned.push(self.entities.spawn(entity));
        }
        Ok(spawned)
    }

    /// Installs a validated region's static collision grid.
    pub fn set_region(&mut self, region: &RegionDefinition) -> Result<(), ash_data::RegionError> {
        region.validate()?;
        self.collision = Some(CollisionGrid::from_region(region));
        Ok(())
    }

    /// Returns the next tile-center waypoint on a deterministic four-way path.
    /// Without an installed region, returns the target position for direct pursuit.
    pub fn next_path_waypoint(&self, from: SimVec2, to: SimVec2) -> Option<SimVec2> {
        let Some(grid) = self.collision.as_ref() else {
            return Some(to);
        };
        grid.next_path_waypoint(from, to)
    }

    pub fn tick_number(&self) -> u64 {
        self.tick
    }

    pub fn entities(&self) -> &EntityStore {
        &self.entities
    }

    pub fn entities_mut(&mut self) -> &mut EntityStore {
        &mut self.entities
    }

    pub fn spawn(&mut self, position: SimVec2, velocity: SimVec2, health: u16) -> crate::EntityId {
        self.entities.spawn(Entity::new(position, velocity, health))
    }

    pub fn tick(&mut self) {
        let collision = self.collision.clone();
        self.entities.for_each_mut(|entity| {
            entity.attack_cooldown_ticks = entity.attack_cooldown_ticks.saturating_sub(1);
            let next_x = entity.position.x.saturating_add(entity.velocity.x);
            if collision
                .as_ref()
                .is_none_or(|grid| !grid.blocks_x(entity.position, next_x))
            {
                entity.position.x = next_x;
            }
            let next_y = entity.position.y.saturating_add(entity.velocity.y);
            if collision
                .as_ref()
                .is_none_or(|grid| !grid.blocks_y(entity.position, next_y))
            {
                entity.position.y = next_y;
            }
        });
        self.tick = self.tick.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::{SimVec2, World};
    use ash_data::{ContentId, RegionAsset, RegionDefinition, SpawnDefinition, SpawnKind, TileId};

    fn open_region() -> RegionDefinition {
        RegionDefinition {
            id: ContentId(1),
            width: 4,
            height: 3,
            tile_size: 10,
            tiles: vec![TileId(0); 12],
            blocked: vec![false; 12],
            spawns: Vec::new(),
        }
    }

    #[test]
    fn loading_region_instantiates_typed_spawns_at_tile_centers() {
        let region = RegionDefinition {
            id: ContentId(9),
            width: 3,
            height: 2,
            tile_size: 64,
            tiles: vec![TileId(0); 6],
            blocked: vec![false; 6],
            spawns: vec![
                SpawnDefinition {
                    id: ContentId(10),
                    kind: SpawnKind::Player,
                    x: 0,
                    y: 1,
                },
                SpawnDefinition {
                    id: ContentId(11),
                    kind: SpawnKind::Enemy,
                    x: 2,
                    y: 0,
                },
                SpawnDefinition {
                    id: ContentId(12),
                    kind: SpawnKind::Npc,
                    x: 1,
                    y: 1,
                },
            ],
        };
        let asset = RegionAsset::new(region).unwrap();
        let mut world = World::new();
        let ids = world.load_region(&asset).unwrap();

        assert_eq!(ids.len(), 3);
        assert_eq!(
            world.entities().get(ids[0]).unwrap().position,
            SimVec2::new(32_000, 96_000)
        );
        assert_eq!(world.entities().get(ids[0]).unwrap().health, 100);
        assert_eq!(world.entities().get(ids[0]).unwrap().faction, 1);
        assert_eq!(
            world.entities().get(ids[1]).unwrap().position,
            SimVec2::new(160_000, 32_000)
        );
        assert_eq!(world.entities().get(ids[1]).unwrap().health, 45);
        assert_eq!(world.entities().get(ids[1]).unwrap().faction, 2);
        assert_eq!(world.entities().get(ids[2]).unwrap().faction, 0);
        assert_eq!(world.entities().len(), 3);
    }

    #[test]
    fn invalid_asset_does_not_spawn_entities() {
        let mut region = open_region();
        region.spawns.push(SpawnDefinition {
            id: ContentId(7),
            kind: SpawnKind::Player,
            x: 0,
            y: 0,
        });
        let mut asset = RegionAsset::new(region).unwrap();
        asset.region.tiles.pop();
        let mut world = World::new();
        assert!(world.load_region(&asset).is_err());
        assert!(world.entities().is_empty());
    }

    #[test]
    fn tick_advances_entities_and_counter_deterministically() {
        let mut world = World::new();
        let id = world.spawn(SimVec2::new(100, -50), SimVec2::new(3, 7), 100);
        world.tick();
        world.tick();
        let entity = world.entities().get(id).expect("entity exists");
        assert_eq!(entity.position, SimVec2::new(106, -36));
        assert_eq!(world.tick_number(), 2);
    }

    #[test]
    fn movement_saturates_instead_of_overflowing() {
        let mut world = World::new();
        let id = world.spawn(SimVec2::new(i32::MAX, 0), SimVec2::new(1, 0), 1);
        world.tick();
        assert_eq!(world.entities().get(id).unwrap().position.x, i32::MAX);
    }

    #[test]
    fn movement_passes_through_open_tiles() {
        let mut world = World::new();
        world.set_region(&open_region()).unwrap();
        let id = world.spawn(SimVec2::new(1_000, 1_000), SimVec2::new(2_000, 0), 1);
        world.tick();
        assert_eq!(
            world.entities().get(id).unwrap().position,
            SimVec2::new(3_000, 1_000)
        );
    }

    #[test]
    fn movement_stops_before_blocked_tile_even_when_velocity_crosses_it() {
        let mut region = open_region();
        region.blocked[1] = true;
        let mut world = World::new();
        world.set_region(&region).unwrap();
        let id = world.spawn(SimVec2::new(1_000, 1_000), SimVec2::new(25_000, 0), 1);
        world.tick();
        assert_eq!(
            world.entities().get(id).unwrap().position,
            SimVec2::new(1_000, 1_000)
        );
    }

    #[test]
    fn axis_separation_allows_sliding_along_a_wall() {
        let mut region = open_region();
        region.blocked[1] = true;
        let mut world = World::new();
        world.set_region(&region).unwrap();
        let id = world.spawn(SimVec2::new(9_000, 1_000), SimVec2::new(2_000, 2_000), 1);
        world.tick();
        assert_eq!(
            world.entities().get(id).unwrap().position,
            SimVec2::new(9_000, 3_000)
        );
    }

    #[test]
    fn region_bounds_are_solid() {
        let mut world = World::new();
        world.set_region(&open_region()).unwrap();
        let id = world.spawn(SimVec2::new(1_000, 1_000), SimVec2::new(-2_000, 0), 1);
        world.tick();
        assert_eq!(
            world.entities().get(id).unwrap().position,
            SimVec2::new(1_000, 1_000)
        );
    }

    #[test]
    fn pathfinding_routes_around_blocked_tiles_deterministically() {
        let mut region = open_region();
        region.blocked[5] = true;
        let mut world = World::new();
        world.set_region(&region).unwrap();

        let waypoint = world
            .next_path_waypoint(SimVec2::new(5_000, 15_000), SimVec2::new(25_000, 15_000))
            .unwrap();
        assert_eq!(waypoint, SimVec2::new(5_000, 5_000));
    }

    #[test]
    fn pathfinding_returns_none_when_a_wall_seals_the_route() {
        let mut region = open_region();
        region.blocked[1] = true;
        region.blocked[5] = true;
        region.blocked[9] = true;
        let mut world = World::new();
        world.set_region(&region).unwrap();

        assert_eq!(
            world.next_path_waypoint(SimVec2::new(5_000, 15_000), SimVec2::new(25_000, 15_000)),
            None
        );
    }

    #[test]
    fn invalid_region_does_not_replace_current_collision_grid() {
        let mut world = World::new();
        world.set_region(&open_region()).unwrap();
        let mut invalid = open_region();
        invalid.blocked.pop();
        assert!(world.set_region(&invalid).is_err());
        let id = world.spawn(SimVec2::new(1_000, 1_000), SimVec2::new(-2_000, 0), 1);
        world.tick();
        assert_eq!(
            world.entities().get(id).unwrap().position,
            SimVec2::new(1_000, 1_000)
        );
    }
}
