# Development roadmap

A gate is complete only when its acceptance criteria are met, tests pass, and documentation is updated.

| Gate | Scope | Exit criteria |
|---|---|---|
| G0 | Repository and build foundation | Rust workspace, Android ARM64 APK workflow, CI, architecture and contribution docs |
| G1 | Core architecture | Generational entity handles, integer simulation primitives, fixed-step clock, typed stable IDs, protocol compatibility tests |
| G2 | Rendering and input | 64×64 pixel-art pipeline, camera, animation, touch-first controls, asset loading |
| G3 | Combat and AI | Movement, combat loop, damage rules, enemy behavior, automated gameplay tests |
| G4 | World and content | Region data, maps, NPCs, items, progression content |
| G5 | Multiplayer transport | Authentication boundary, session lifecycle, replication, prediction and reconciliation |
| G6 | Authoritative server | Region lifecycle, 16-player capacity target, persistence boundaries, operational metrics |
| G7 | Online features | Inventory, progression, optional PvP, party/social systems |
| G8 | Release readiness | Device profiling, security review, compatibility testing, release pipeline and operational docs |

## Product constraints

- Primary client: Android ARM64; secondary development target: desktop Linux.
- 2D top-down action RPG with 64×64 pixel-art assets.
- Online-only multiplayer; no local multiplayer or offline progression is planned.
- Target 16 concurrent players per region.
- Target 45–60 FPS on supported mid-range Android devices. This is an objective, not a measured guarantee.
- Server-authoritative outcomes for combat, inventory, progression, and PvP.

## G0 status
- [x] Repository initialized.
- [x] Rust workspace and initial client shell.
- [x] Android ARM64 build workflow defined.
- [x] Rust CI passed on commit 5de4680.
- [x] Android ARM64 APK workflow passed on commit b4779fa.
- [ ] APK installed and smoke-tested on a physical Android ARM64 device.

## G1 status
- [x] Generational runtime entity handles.
- [x] Integer simulation coordinates and deterministic tick boundary.
- [x] Fixed-step accumulator with catch-up cap.
- [x] Typed persistent identity primitives.
- [x] Protocol compatibility check and tests.
- [x] Rust CI and Android build verified on commit b4779fa.

## G2 status
- [x] Macroquad top-down field scene and player placeholder.
- [x] Camera follows player using pure world-to-screen transform.
- [x] 64×64 tile grid and 16:9 logical viewport.
- [x] Keyboard and touch D-pad input.
- [x] Viewport and camera transform unit tests.
- [x] Rust CI and Android ARM64 APK verified on commit 7d47000.
- [ ] Physical-device visual smoke test.

## G3 status
- [x] Faction and per-entity melee cooldown primitives.
- [x] Integer-distance melee validation and friendly-fire rejection.
- [x] Damage clamping and defeated-state representation.
- [x] Deterministic enemy chase and attack state machine.
- [x] Player keyboard/touch attack input and combat feedback.
- [x] Player/enemy health-bar presentation.
- [x] Automated combat and enemy state-transition tests.
- [x] World movement now resolves against the active region collision grid.
- [x] Deterministic four-way BFS enemy pursuit around static obstacles.
- [ ] Enemy leash/return behavior and pathfinding performance profiling.
- [ ] Physical-device combat and collision smoke test.

## G4 status
- [x] Static region definition with stable content ID, dimensions, tile size, and row-major tile grid.
- [x] Typed player/enemy/NPC spawn markers.
- [x] Structural validation for dimensions, tile/collision counts, duplicate spawn IDs, and spawn bounds.
- [x] Static per-tile collision grid and bounds-safe lookup.
- [x] Validated region collision grid integrated into ash-core world movement.
- [x] Strict JSON region asset envelope with format identifier and schema version 1.
- [x] Decode-time structural validation and round-trip/version/format tests.
- [x] Starter region JSON fixture.
- [x] Client embedded region loading and spawn instantiation.
- [x] Dedicated server file-based region loading and spawn instantiation.
- [x] Runtime region entity ownership and safe unload/reload generation tracking.
- [x] Server-side player-session admission and 16-player capacity enforcement (transport-independent).
- [x] Multi-region session directory with global session/character uniqueness and safe region removal.
- [x] Transport-independent protocol handshake and credential-verifier boundary wired into region admission/disconnect lifecycle.
- [x] Bounded length-prefixed wire framing with incremental decoding and malformed/oversized frame tests.
- [x] TCP listener with framed hello/authentication handshake, injected credential verifier, bounded frame reads, idle timeout/heartbeat handling, and a configurable concurrent-connection cap.
- [x] Loopback TCP integration tests for successful handshake, ping/pong heartbeat, invalid credentials, and disconnect cleanup.
- [x] Per-IP handshake rate limiting with bounded tracked-address state and sliding-window expiry.
- [x] Native TLS listener with PEM certificate/private-key loading and bounded TLS handshake timeout.
- [ ] Production credential verifier, deployment certificate provisioning/rotation, and client-side network integration.
- [ ] Collision footprints, NPC definitions, item definitions, and progression content.
