//! Deterministic, platform-independent simulation primitives.
mod combat;
mod entity;
mod fixed_step;
mod ids;
mod world;

pub use combat::{
    chase_target, try_melee_attack, update_enemy, AttackResult, AttackSpec, EnemyState,
};
pub use entity::{Entity, EntityStore, SimVec2};
pub use fixed_step::{FixedStepper, StepBatch};
pub use ids::EntityId;
pub use world::{RegionInstance, World};
