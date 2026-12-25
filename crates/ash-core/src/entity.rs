use crate::EntityId;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SimVec2 {
    /// Position in milliworld units (1 world unit = 1,000).
    pub x: i32,
    pub y: i32,
}

impl SimVec2 {
    pub const ZERO: Self = Self { x: 0, y: 0 };

    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    pub id: EntityId,
    pub position: SimVec2,
    /// Per-tick displacement in milliworld units.
    pub velocity: SimVec2,
    pub health: u16,
    /// Combat faction; entities sharing a faction are allies.
    pub faction: u8,
    /// Remaining simulation ticks before this entity can attack again.
    pub attack_cooldown_ticks: u16,
}

impl Entity {
    pub fn new(position: SimVec2, velocity: SimVec2, health: u16) -> Self {
        Self {
            id: EntityId::INVALID,
            position,
            velocity,
            health,
            faction: 0,
            attack_cooldown_ticks: 0,
        }
    }
}

/// Compact slot-map storage. Entity handles include a generation to reject stale references.
#[derive(Debug, Default)]
pub struct EntityStore {
    slots: Vec<Slot>,
    free: Vec<u32>,
    len: usize,
}

#[derive(Debug, Default)]
struct Slot {
    generation: u32,
    entity: Option<Entity>,
}

impl EntityStore {
    pub fn spawn(&mut self, mut entity: Entity) -> EntityId {
        let index = if let Some(index) = self.free.pop() {
            index
        } else {
            let index = self.slots.len() as u32;
            self.slots.push(Slot::default());
            index
        };
        let slot = &mut self.slots[index as usize];
        let id = EntityId::new(index, slot.generation);
        entity.id = id;
        slot.entity = Some(entity);
        self.len += 1;
        id
    }

    pub fn get(&self, id: EntityId) -> Option<&Entity> {
        let slot = self.slots.get(id.index() as usize)?;
        (slot.generation == id.generation())
            .then_some(slot.entity.as_ref())
            .flatten()
    }

    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        let slot = self.slots.get_mut(id.index() as usize)?;
        (slot.generation == id.generation())
            .then_some(slot.entity.as_mut())
            .flatten()
    }

    pub fn despawn(&mut self, id: EntityId) -> Option<Entity> {
        let slot = self.slots.get_mut(id.index() as usize)?;
        if slot.generation != id.generation() {
            return None;
        }
        let entity = slot.entity.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(id.index());
        self.len -= 1;
        Some(entity)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Visits live entities in stable slot order.
    pub fn for_each_mut(&mut self, mut f: impl FnMut(&mut Entity)) {
        for slot in &mut self.slots {
            if let Some(entity) = slot.entity.as_mut() {
                f(entity);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Entity, EntityStore, SimVec2};

    #[test]
    fn stale_handles_do_not_resolve_after_slot_reuse() {
        let mut store = EntityStore::default();
        let old = store.spawn(Entity::new(SimVec2::ZERO, SimVec2::ZERO, 10));
        assert!(store.despawn(old).is_some());
        let new = store.spawn(Entity::new(SimVec2::ZERO, SimVec2::ZERO, 10));
        assert_eq!(old.index(), new.index());
        assert_ne!(old.generation(), new.generation());
        assert!(store.get(old).is_none());
        assert!(store.get(new).is_some());
    }

    #[test]
    fn entity_count_tracks_lifecycle() {
        let mut store = EntityStore::default();
        let id = store.spawn(Entity::new(SimVec2::ZERO, SimVec2::ZERO, 1));
        assert_eq!(store.len(), 1);
        store.despawn(id);
        assert!(store.is_empty());
    }
}
