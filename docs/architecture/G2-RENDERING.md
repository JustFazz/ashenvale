# G2 — Rendering and input foundation

## Scope

G2 introduces a Macroquad top-down field scene while keeping simulation state in
`ash-core`. The client uses a fixed logical canvas of 320×180 units (16:9), a
64×64 world tile grid, a camera centered on the local player, and a touch-friendly
direction pad. Keyboard WASD and arrow keys remain available for desktop development.

## Rendering boundary

- `ash-core::World` owns the player's simulation position and fixed-step updates.
- `src/rendering.rs` contains pure viewport and world-to-screen transforms.
- `src/main.rs` owns Macroquad drawing and translates input into per-tick velocity.
- The placeholder terrain and player are generated from drawing primitives. No external
  art assets are required for the first render smoke test.
- The viewport preserves 16:9 aspect ratio and maps pointer coordinates back to logical
  coordinates, rejecting points in the letterbox.

## Input and simulation

Movement is sampled once per rendered frame and applied at the fixed simulation tick.
Diagonal movement uses a reduced per-axis displacement. The fixed-step catch-up limit
remains five ticks to avoid unbounded work after a stalled frame.

## Acceptance criteria

- [x] Macroquad renders a top-down tile field and player marker.
- [x] Camera follows the player using world-to-screen coordinates.
- [x] Logical viewport preserves 16:9 aspect ratio.
- [x] Pointer-to-logical mapping rejects letterbox input.
- [x] Keyboard and on-screen directional controls are implemented.
- [x] Coordinate and viewport transformations have unit tests.
- [ ] GitHub Rust CI and Android ARM64 APK workflow pass.
- [ ] Visual smoke test on a physical Android device.

## Known limitation

This gate establishes the rendering and input architecture, not a final asset pipeline.
Sprite atlases, animation state machines, touch dead zones, camera smoothing, and
device-specific performance profiling remain follow-up work. The current primitive
scene is intentionally an asset-free rendering test fixture.
