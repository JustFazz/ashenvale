use ash_data::RegionDefinition;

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

    /// Installs a validated region's static collision grid.
    pub fn set_region(&mut self, region: &RegionDefinition) -> Result<(), ash_data::RegionError> {
        region.validate()?;
        self.collision = Some(CollisionGrid::from_region(region));
        Ok(())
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
    use ash_data::{ContentId, RegionDefinition, TileId};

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
