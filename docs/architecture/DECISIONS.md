# Architecture decision records

## ADR-0001: Rust and Macroquad for the client
- Status: Accepted for G0.
- Context: Android is the primary platform; the project needs a lightweight 2D renderer and Rust codebase.
- Decision: Use Rust with Macroquad for the initial client foundation.
- Consequences: Fast iteration and a compact 2D-oriented framework. Android packaging depends on Macroquad-compatible APK tooling. Re-evaluate only with measured limitations.

## ADR-0002: Android ARM64 first
- Status: Accepted.
- Context: The primary deployment target is modern Android hardware.
- Decision: Build aarch64-linux-android / arm64-v8a initially.
- Consequences: Smaller CI scope and no 32-bit compatibility promise in G0. Additional ABIs require an explicit product decision.

## ADR-0003: Server-authoritative online multiplayer
- Status: Accepted as a product constraint.
- Context: The game is online-only, supports up to 16 players per region, and includes optional PvP.
- Decision: Persistent and competitive game outcomes are server-authoritative.
- Consequences: Client prediction and reconciliation will be needed; server hosting and networking costs must be considered in later gates.

## ADR-0004: Defer ECS selection
- Status: Accepted for G0.
- Context: Choosing an ECS before gameplay entities and update requirements are known adds complexity without validating value.
- Decision: Keep G0 gameplay primitives small and independent. Evaluate a lightweight ECS in G1.
- Consequences: Avoid prematurely coupling game logic to an ECS framework.
