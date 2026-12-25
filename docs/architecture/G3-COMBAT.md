# G3 — Combat and enemy behavior

## Scope

G3 connects deterministic combat primitives to the playable client. The simulation
API remains usable by the authoritative server; the current client encounter is a
local integration fixture, not networked or server-authoritative gameplay.

## Implemented rules

- Entities have a faction identifier and per-attacker melee cooldown.
- Melee range uses squared integer distance in milliworld units.
- Friendly fire is rejected and damage is clamped to remaining health.
- Player attacks are triggered by Space or the on-screen ATK control. Edge-triggered attacks are buffered until a simulation tick consumes them, so low render rates do not drop taps.
- The test enemy follows the player, stops inside melee range, and attacks on cooldown.
- Enemy states are Idle, Chase, Attack, and Defeated.
- Player and enemy health bars and short combat feedback are rendered by the client.

## API

- `AttackSpec`: damage, range, and cooldown in simulation ticks.
- `try_melee_attack`: validates entities, faction, cooldown, and range before mutation.
- `chase_target`: deterministic four-direction steering.
- `update_enemy`: updates enemy state, movement, and attack resolution.

## Test coverage

Automated tests cover successful hits, cooldown enforcement, range rejection,
friendly-fire rejection, lethal damage clamping, chase steering, and enemy state
transitions. The client uses the same combat API as the core simulation.

## Remaining work

- [ ] Collision/hitbox model and obstacle-aware movement.
- [ ] Return/leash behavior and more complete enemy state transitions.
- [ ] Combat balancing data and content validation.
- [ ] Network replication through the authoritative server.
- [ ] Physical-device combat smoke test and touch usability verification.

The current client encounter uses placeholder geometry and fixed test values.
It is intended to validate the combat loop, not final gameplay balance or art.
