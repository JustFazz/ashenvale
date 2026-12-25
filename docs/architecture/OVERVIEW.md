# Architecture overview

## High-level topology

```text
Android client (Macroquad)
  ├── rendering, UI, audio, touch input
  ├── local presentation state
  └── ash-protocol client
             │
             │ versioned network messages (future gate)
             ▼
Dedicated server (Tokio)
  ├── authentication/session boundary
  ├── authoritative simulation
  ├── region lifecycle (16-player target)
  └── persistence boundary

Shared Rust crates
  ├── ash-core      platform-independent gameplay primitives
  ├── ash-protocol  wire types and protocol version
  └── ash-data      validated content identifiers and schemas
```

## Crate ownership
- Root package (ashenvale-client): Macroquad application, rendering, device input, audio, and presentation.
- ash-core: gameplay rules and data structures independent of renderer and operating system.
- ash-protocol: serializable, versioned client/server messages. Never trust client claims for authoritative state.
- ash-data: content identifiers, schemas, and validation for shared game definitions.
- ash-server: dedicated server process and authoritative simulation.

## Authority model
The client is untrusted. It may predict movement and render immediate feedback, but the server validates and commits authoritative outcomes. Persistent inventory, progression, combat results, and PvP outcomes must never be accepted solely from client state.

## Android constraints
- Initial ABI: aarch64-linux-android (arm64-v8a).
- Touch-first interaction; keyboard and mouse are development conveniences.
- Avoid blocking work on the render thread.
- Profile on representative physical devices before making performance claims.
- Keep assets compressed and load large content incrementally as world streaming is implemented.

## Networking direction
G0 defines protocol boundaries only. Transport, encryption, authentication, reconnect behavior, tick rate, replication strategy, and persistence are not implemented. These decisions belong in later gate design records and must be tested before production use.

## Dependency policy
Prefer small, maintained dependencies. Keep the Android client free of server-only runtime dependencies. ECS selection is deferred until G1, when entity lifecycle, system scheduling, and memory layout can be evaluated against actual gameplay requirements.
