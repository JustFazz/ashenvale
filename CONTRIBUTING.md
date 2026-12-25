# Contributing

## Setup
- Install stable Rust with rustfmt and clippy.
- Android builds require the Android SDK/NDK, JDK, and Macroquad-compatible APK tooling.
- The initial Android ABI is aarch64 only.

## Required checks
```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Engineering rules
- Keep platform-independent logic in shared crates.
- Keep rendering and device input in the client.
- The server is authoritative for persistent and competitive game state.
- Network messages must be explicit, serializable, and versioned.
- Avoid dependencies without a concrete requirement.
- Never commit credentials, signing keys, production endpoints, or generated build output.

Every feature should reference its gate and acceptance criteria in docs/ROADMAP.md. Update specifications and tests in the same change.
