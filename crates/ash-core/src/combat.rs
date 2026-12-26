//! Deterministic melee combat and a minimal target-seeking enemy behavior.

use crate::{EntityId, SimVec2, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackSpec {
    pub damage: u16,
    /// Maximum center-to-center distance in milliworld units.
    pub range: i32,
    /// Number of simulation ticks before the attacker can attack again.
    pub cooldown_ticks: u16,
}

impl AttackSpec {
    pub const fn new(damage: u16, range: i32, cooldown_ticks: u16) -> Self {
        Self {
            damage,
            range,
            cooldown_ticks,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackResult {
    Hit { damage: u16, remaining_health: u16 },
    InvalidEntity,
    SameEntity,
    FriendlyTarget,
    OutOfRange,
    AttackerCoolingDown,
    TargetDefeated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyState {
    Idle,
    Chase,
    Attack,
    Defeated,
}

/// Attempts a melee hit. All validation is performed before mutating either entity.
pub fn try_melee_attack(
    world: &mut World,
    attacker_id: EntityId,
    target_id: EntityId,
    spec: AttackSpec,
) -> AttackResult {
    if attacker_id == target_id {
        return AttackResult::SameEntity;
    }

    let Some(attacker) = world.entities().get(attacker_id) else {
        return AttackResult::InvalidEntity;
    };
    let Some(target) = world.entities().get(target_id) else {
        return AttackResult::InvalidEntity;
    };

    if attacker.health == 0 || target.health == 0 {
        return AttackResult::TargetDefeated;
    }
    if attacker.faction == target.faction {
        return AttackResult::FriendlyTarget;
    }
    if attacker.attack_cooldown_ticks > 0 {
        return AttackResult::AttackerCoolingDown;
    }

    let dx = i128::from(attacker.position.x) - i128::from(target.position.x);
    let dy = i128::from(attacker.position.y) - i128::from(target.position.y);
    let range = i128::from(spec.range.max(0));
    if dx * dx + dy * dy > range * range {
        return AttackResult::OutOfRange;
    }

    let damage = spec.damage.min(target.health);
    let remaining_health = target.health - damage;
    if let Some(target) = world.entities_mut().get_mut(target_id) {
        target.health = remaining_health;
    }
    if let Some(attacker) = world.entities_mut().get_mut(attacker_id) {
        attacker.attack_cooldown_ticks = spec.cooldown_ticks;
    }

    AttackResult::Hit {
        damage,
        remaining_health,
    }
}

/// Updates one enemy's deterministic state and performs its attack when in range.
/// Returns the attack result only while the enemy is in its attack state.
pub fn update_enemy(
    world: &mut World,
    enemy_id: EntityId,
    target_id: EntityId,
    speed: i32,
    attack: AttackSpec,
) -> (EnemyState, Option<AttackResult>) {
    let Some(enemy) = world.entities().get(enemy_id) else {
        return (EnemyState::Idle, None);
    };
    let Some(target) = world.entities().get(target_id) else {
        return (EnemyState::Idle, None);
    };

    if enemy.health == 0 {
        if let Some(enemy) = world.entities_mut().get_mut(enemy_id) {
            enemy.velocity = SimVec2::ZERO;
        }
        return (EnemyState::Defeated, None);
    }
    if target.health == 0 {
        if let Some(enemy) = world.entities_mut().get_mut(enemy_id) {
            enemy.velocity = SimVec2::ZERO;
        }
        return (EnemyState::Idle, None);
    }

    let dx = i128::from(target.position.x) - i128::from(enemy.position.x);
    let dy = i128::from(target.position.y) - i128::from(enemy.position.y);
    let range = i128::from(attack.range.max(0));
    if dx * dx + dy * dy <= range * range {
        if let Some(enemy) = world.entities_mut().get_mut(enemy_id) {
            enemy.velocity = SimVec2::ZERO;
        }
        let result = try_melee_attack(world, enemy_id, target_id, attack);
        (EnemyState::Attack, Some(result))
    } else {
        chase_target(world, enemy_id, target_id, speed);
        (EnemyState::Chase, None)
    }
}

/// Gives an enemy deterministic four-direction movement toward a target.
/// The enemy stops when already at the target or when either entity is defeated.
pub fn chase_target(
    world: &mut World,
    enemy_id: EntityId,
    target_id: EntityId,
    speed: i32,
) -> bool {
    let Some(enemy) = world.entities().get(enemy_id) else {
        return false;
    };
    let Some(target) = world.entities().get(target_id) else {
        return false;
    };
    if enemy.health == 0 || target.health == 0 {
        return false;
    }

    let waypoint = world.next_path_waypoint(enemy.position, target.position);
    let velocity = if let Some(waypoint) = waypoint {
        let dx = i64::from(waypoint.x) - i64::from(enemy.position.x);
        let dy = i64::from(waypoint.y) - i64::from(enemy.position.y);
        if dx == 0 && dy == 0 {
            SimVec2::ZERO
        } else if dx.abs() >= dy.abs() {
            SimVec2::new(if dx > 0 { speed.max(0) } else { -speed.max(0) }, 0)
        } else {
            SimVec2::new(0, if dy > 0 { speed.max(0) } else { -speed.max(0) })
        }
    } else {
        SimVec2::ZERO
    };

    if let Some(enemy) = world.entities_mut().get_mut(enemy_id) {
        enemy.velocity = velocity;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{
        chase_target, try_melee_attack, update_enemy, AttackResult, AttackSpec, EnemyState,
    };
    use crate::{SimVec2, World};

    fn combat_world() -> (World, crate::EntityId, crate::EntityId) {
        let mut world = World::new();
        let player = world.spawn(SimVec2::ZERO, SimVec2::ZERO, 100);
        let enemy = world.spawn(SimVec2::new(2_000, 0), SimVec2::ZERO, 35);
        world.entities_mut().get_mut(player).unwrap().faction = 1;
        world.entities_mut().get_mut(enemy).unwrap().faction = 2;
        (world, player, enemy)
    }

    #[test]
    fn melee_attack_applies_damage_and_starts_cooldown() {
        let (mut world, player, enemy) = combat_world();
        let result = try_melee_attack(&mut world, player, enemy, AttackSpec::new(12, 2_000, 8));
        assert_eq!(
            result,
            AttackResult::Hit {
                damage: 12,
                remaining_health: 23
            }
        );
        assert_eq!(world.entities().get(enemy).unwrap().health, 23);
        assert_eq!(
            world.entities().get(player).unwrap().attack_cooldown_ticks,
            8
        );
        assert_eq!(
            try_melee_attack(&mut world, player, enemy, AttackSpec::new(12, 2_000, 8)),
            AttackResult::AttackerCoolingDown
        );
    }

    #[test]
    fn range_and_faction_are_checked_before_damage() {
        let (mut world, player, enemy) = combat_world();
        assert_eq!(
            try_melee_attack(&mut world, player, enemy, AttackSpec::new(10, 1_999, 2)),
            AttackResult::OutOfRange
        );
        world.entities_mut().get_mut(enemy).unwrap().faction = 1;
        assert_eq!(
            try_melee_attack(&mut world, player, enemy, AttackSpec::new(10, 3_000, 2)),
            AttackResult::FriendlyTarget
        );
        assert_eq!(world.entities().get(enemy).unwrap().health, 35);
    }

    #[test]
    fn damage_is_clamped_to_remaining_health() {
        let (mut world, player, enemy) = combat_world();
        assert_eq!(
            try_melee_attack(&mut world, player, enemy, AttackSpec::new(99, 2_000, 1)),
            AttackResult::Hit {
                damage: 35,
                remaining_health: 0
            }
        );
    }

    #[test]
    fn enemy_chases_on_dominant_axis_and_stops_at_target() {
        let (mut world, player, enemy) = combat_world();
        assert!(chase_target(&mut world, enemy, player, 500));
        assert_eq!(
            world.entities().get(enemy).unwrap().velocity,
            SimVec2::new(-500, 0)
        );
        world.entities_mut().get_mut(enemy).unwrap().position = SimVec2::ZERO;
        assert!(chase_target(&mut world, enemy, player, 500));
        assert_eq!(world.entities().get(enemy).unwrap().velocity, SimVec2::ZERO);
    }

    #[test]
    fn enemy_chase_uses_region_pathfinding_waypoint() {
        use ash_data::{ContentId, RegionDefinition, TileId};

        let (mut world, player, enemy) = combat_world();
        let region = RegionDefinition {
            id: ContentId(9),
            width: 4,
            height: 3,
            tile_size: 10,
            tiles: vec![TileId(0); 12],
            blocked: vec![
                false, false, false, false,
                false, true, false, false,
                false, false, false, false,
            ],
            spawns: Vec::new(),
        };
        world.set_region(&region).unwrap();
        world.entities_mut().get_mut(player).unwrap().position = SimVec2::new(25_000, 15_000);
        world.entities_mut().get_mut(enemy).unwrap().position = SimVec2::new(5_000, 15_000);

        assert!(chase_target(&mut world, enemy, player, 500));
        assert_eq!(
            world.entities().get(enemy).unwrap().velocity,
            SimVec2::new(0, -500)
        );
    }

    #[test]
    fn enemy_transitions_from_chase_to_attack_and_defeated() {
        let (mut world, player, enemy) = combat_world();
        world.entities_mut().get_mut(enemy).unwrap().position = SimVec2::new(3_000, 0);
        let spec = AttackSpec::new(7, 2_000, 3);

        let (state, result) = update_enemy(&mut world, enemy, player, 500, spec);
        assert_eq!(state, EnemyState::Chase);
        assert_eq!(result, None);
        world.entities_mut().get_mut(enemy).unwrap().position = SimVec2::new(1_500, 0);

        let (state, result) = update_enemy(&mut world, enemy, player, 500, spec);
        assert_eq!(state, EnemyState::Attack);
        assert_eq!(
            result,
            Some(AttackResult::Hit {
                damage: 7,
                remaining_health: 93
            })
        );
        assert_eq!(world.entities().get(enemy).unwrap().velocity, SimVec2::ZERO);

        world.entities_mut().get_mut(enemy).unwrap().health = 0;
        let (state, result) = update_enemy(&mut world, enemy, player, 500, spec);
        assert_eq!(state, EnemyState::Defeated);
        assert_eq!(result, None);
    }
}
