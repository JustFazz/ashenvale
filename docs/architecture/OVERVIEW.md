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

## Networking status
The server now has a bounded TCP listener with length-prefixed JSON frames, protocol hello validation, an injected credential-verifier boundary, session admission, connection limits, handshake/idle timeouts, heartbeat ping/pong, and a per-IP sliding-window limit of 10 accepted connection attempts per 60 seconds. The limiter prunes expired entries and caps tracked IP addresses at 4,096. Loopback integration tests cover successful handshake, invalid credentials, heartbeat, capacity rejection, and disconnect cleanup; unit tests cover per-IP isolation, window expiry, and tracking-capacity behavior.

This is an early G5 transport foundation, not a production-ready public service. Native TLS or a trusted TLS terminator, a production credential verifier, client-side network integration, replication, reconnect behavior, and persistence remain outstanding. The current limiter is process-local and is not a substitute for edge/network-layer abuse controls. Do not expose the listener directly to untrusted networks until transport encryption and production abuse controls are in place.

## Dependency policy
Prefer small, maintained dependencies. The current entity store is an in-house generational slot map. Add an ECS dependency only if profiling demonstrates a measurable benefit.
