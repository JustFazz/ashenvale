# Ashenvale: Echoes of the Crown

A mobile-first, online 2D action RPG built with Rust and Macroquad.

> Project status: G2 — rendering and input foundation in progress. This repository is a clean rebuild; the previous Godot implementation is not part of this codebase.

## Current targets

- Primary platform: Android, `arm64-v8a`
- Secondary platform: Linux desktop (development)
- Rendering: Macroquad
- Language: Rust
- Multiplayer: online-only, server-authoritative
- Region capacity target: 16 players
- Frame-rate target: 45–60 FPS on supported devices

## Workspace

- `crates/ash-core`: platform-independent gameplay primitives
- `crates/ash-protocol`: versioned client/server wire types
- `crates/ash-data`: shared game data and validation
- `crates/ash-server`: dedicated server foundation
- `src/`: Macroquad client and rendering transforms
- `docs/`: specifications, architecture, gates, and development records
- `.github/workflows/`: CI and Android APK build

## Build locally

Install a stable Rust toolchain and the Android SDK/NDK for Android builds.

Desktop development:

```sh
cargo run
```

Checks:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Android APK (ARM64):

```sh
cargo install cargo-quad-apk
cargo quad-apk build --release
```

The Android build is also available through GitHub Actions. Open **Actions → Android APK → Artifacts** after a successful workflow run.

## Development principles

1. Keep the client thin; authoritative gameplay state belongs to the server.
2. Keep shared gameplay and protocol crates independent of rendering.
3. Prefer explicit, versioned network messages.
4. Every gate must have documented acceptance criteria and automated tests where practical.
5. Do not commit signing keys, credentials, or private production configuration.

## Documentation

Start with [the project roadmap](docs/ROADMAP.md), [architecture](docs/architecture/OVERVIEW.md), [G2 rendering notes](docs/architecture/G2-RENDERING.md), and [contributing guide](CONTRIBUTING.md).
