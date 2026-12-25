# G3 — Combat and enemy behavior

## Scope

G3 establishes deterministic, server-usable combat primitives in `ash-core`.
It does not yet add network replication, animation timing, hitboxes, loot, or
client-authoritative combat.

## Implemented rules

- Entities have a faction identifier and per-attacker melee cooldown.
- Melee range uses squared integer distance in milliworld units; no floating-point
  math is used in hit validation.
- Friendly fire is rejected when faction identifiers match.
- Damage is clamped to remaining health. Zero health represents a defeated entity.
- Cooldown begins only after a successful hit.
- The initial enemy behavior chooses the dominant axis and moves toward a living target.
  This is a deterministic four-direction steering primitive, not pathfinding.

## API

- `AttackSpec`: damage, range, and cooldown in simulation ticks.
- `try_melee_attack`: validates entities, faction, cooldown, and range before mutation.
- `chase_target`: sets an enemy's per-tick velocity toward a target.

## Test coverage

Automated tests cover successful hits, cooldown enforcement, range rejection,
friendly-fire rejection, lethal damage clamping, and deterministic chase steering.

## Remaining G3 work

- [ ] Client attack input, attack feedback, and health-bar presentation.
- [ ] Collision/hitbox model and obstacle-aware movement.
- [ ] Enemy state machine (idle, chase, attack, return, defeated).
- [ ] Combat balancing data and content validation.
- [ ] CI and Android ARM64 build verification for this gate.
- [ ] Physical-device combat smoke test.
