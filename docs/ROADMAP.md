# Development roadmap

A gate is complete only when its acceptance criteria are met, tests pass, and documentation is updated.

| Gate | Scope | Exit criteria |
|---|---|---|
| G0 | Repository and build foundation | Rust workspace, Android ARM64 APK workflow, CI, architecture and contribution docs |
| G1 | Core architecture | Entity model, deterministic simulation boundaries, protocol compatibility policy, stable IDs |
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
- Server-authoritative outcomes for combat, inventory, progression, and other persistent state.
- English is the initial authoring language; localization support is required.

## G0 status
- [x] Repository initialized.
- [x] Rust workspace and initial client shell.
- [x] Android ARM64 build workflow defined.
- [x] CI checks defined.
- [x] Architecture and roadmap documentation added.
- [ ] First GitHub Actions run verified.
- [ ] APK installed and smoke-tested on a physical Android ARM64 device.

G0 remains in progress until the final two checks pass.
