# G1 — Core architecture

## Runtime identity vs persistent identity
- EntityId is a runtime-only generational handle (slot index + generation). It prevents stale references after slot reuse.
- AccountId, CharacterId, ServerId, and ItemInstanceId are persistent typed 128-bit identifiers.
- ContentId is a stable 64-bit identifier for authored definitions.
- Never serialize EntityId as a persistent account, character, or item identity.

## Simulation contract
- Simulation advances only through explicit World::tick calls.
- World::tick represents one fixed simulation tick; rendering frame delta is not passed into gameplay.
- Coordinates use signed integer milliworld units (1 world unit = 1,000 units) to avoid floating-point drift in core movement.
- Entity iteration uses stable slot order.
- Position arithmetic saturates instead of overflowing.
- FixedStepper uses integer nanoseconds, caps catch-up steps, and reports dropped simulation time. Callers must log dropped time; do not silently treat it as normal gameplay.

## Determinism boundary
The core aims for deterministic state transitions for identical ordered inputs and identical code version. This is not yet a complete lockstep guarantee: random-number generation, collision ordering, content versioning, authoritative command ordering, and cross-version replay are future work. The server remains authoritative.

## ECS decision
G1 uses a small generational slot-map entity store, not a third-party ECS. This keeps the runtime footprint small and makes lifecycle semantics explicit. Revisit only after profiling real entity counts and system scheduling needs.

## Tests
- Stale handles fail after despawn and slot reuse.
- Entity counts remain correct through lifecycle changes.
- Fixed-step accumulation and catch-up caps are covered.
- World ticks produce repeatable integer movement.
- Protocol compatibility checks reject mismatched major protocol versions.
