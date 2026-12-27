# Architecture overview

## High-level topology

```text
Android client (Macroquad)
  ├── rendering, UI, audio, touch input
  ├── presentation interpolation
  └── ash-protocol client
             │
             │ versioned messages (G5)
             ▼
Dedicated server (Tokio)
  ├── authentication/session boundary
  ├── authoritative ash-core simulation
  ├── region lifecycle (16-player enforced admission)
  ├── per-region session registry (transport-independent)
  └── persistence boundary

Shared Rust crates
  ├── ash-core      integer simulation, entity lifecycle, fixed-step clock
  ├── ash-protocol  serializable, versioned wire types
  └── ash-data      typed persistent IDs and content schemas
```

## Crate ownership
- Root package (ashenvale-client): Macroquad rendering, UI, device input, audio, and presentation only.
- ash-core: platform-independent simulation, runtime entity handles, and fixed-step primitives.
- ash-protocol: serializable, versioned client/server messages and compatibility checks.
- ash-data: persistent typed IDs, content definitions, and validation.
- ash-server: dedicated server process; it will own authoritative simulation and persistence.

## Authority model
The client is untrusted. It may predict movement and render immediate feedback, but the server validates and commits authoritative outcomes. Persistent inventory, progression, combat results, and PvP outcomes must never be accepted solely from client state.

## Android constraints
- Initial ABI: aarch64-linux-android (arm64-v8a).
- Touch-first interaction; keyboard and mouse are development conveniences.
- Avoid blocking work on the render thread.
- Profile on representative physical devices before making performance claims.
- Keep assets compressed and load large content incrementally as world streaming is implemented.

## Determinism boundary
The core uses integer milliworld coordinates and explicit fixed ticks. This reduces cross-platform floating-point divergence, but full deterministic replay still requires specified input ordering, RNG, collision ordering, and content versions.

## Networking direction
G1 defines protocol compatibility and message boundaries only. Transport, encryption, authentication, reconnect behavior, replication, and persistence are not implemented.

## Dependency policy
Prefer small, maintained dependencies. The current entity store is an in-house generational slot map. Add an ECS dependency only if profiling demonstrates a measurable benefit.
