# Architecture decision records

## ADR-0001: Rust and Macroquad for the client
- Status: Accepted for G0.
- Decision: Use Rust with Macroquad for the initial Android-first 2D client.
- Consequences: Compact 2D framework; Android packaging uses cargo-quad-apk tooling.

## ADR-0002: Android ARM64 first
- Status: Accepted.
- Decision: Initial deployment ABI is aarch64-linux-android / arm64-v8a.
- Consequences: No 32-bit compatibility promise.

## ADR-0003: Server-authoritative online multiplayer
- Status: Accepted.
- Decision: Persistent and competitive game outcomes are server-authoritative.
- Consequences: Client prediction/reconciliation and server operations are later-gate requirements.

## ADR-0004: Defer third-party ECS
- Status: Superseded by G1 implementation.
- Decision: Use a small generational slot-map entity store until profiling justifies a full ECS.
- Consequences: Minimal dependency footprint; systems and component storage can be expanded incrementally.

## ADR-0005: Integer simulation coordinates
- Status: Accepted for G1.
- Decision: Core world positions and per-tick movement use signed integer milliworld units.
- Consequences: Predictable arithmetic and no floating-point accumulation in basic movement. Rendering converts to floating-point presentation coordinates at the boundary.

## ADR-0006: Fixed-step simulation
- Status: Accepted for G1.
- Decision: Gameplay advances through explicit fixed ticks; rendering cadence is independent.
- Consequences: Catch-up is capped to protect mobile frame time. Dropped time must be observable and addressed by server policy.
