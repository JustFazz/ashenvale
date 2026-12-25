use crate::{Entity, EntityStore, SimVec2};

/// Minimal authoritative simulation world. One call to tick advances exactly one simulation tick.
#[derive(Debug, Default)]
pub struct World {
    tick: u64,
    entities: EntityStore,
}

impl World {
    pub fn new() -> Self {
        Self::default()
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
        self.entities.for_each_mut(|entity| {
            entity.attack_cooldown_ticks = entity.attack_cooldown_ticks.saturating_sub(1);
            entity.position.x = entity.position.x.saturating_add(entity.velocity.x);
            entity.position.y = entity.position.y.saturating_add(entity.velocity.y);
        });
        self.tick = self.tick.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::{SimVec2, World};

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
}
