# Development workflow

## Local checks
```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Android build
The repository is configured for the ARM64 Android target only. The Macroquad-compatible APK toolchain is used in the Android workflow.

The release APK is uploaded as a GitHub Actions artifact. It is not automatically published to a public release. Release signing and Play Store distribution are deferred until release requirements are defined.

## Versioning
- Rust crate versions start at 0.1.0 while the game is pre-alpha.
- Protocol compatibility is represented by PROTOCOL_VERSION.
- Breaking protocol changes must increment the protocol version and include migration/compatibility notes.
- Use annotated Git tags in the form v0.x.y for release candidates once the release pipeline is established.

## Security
Do not store signing material, access tokens, server credentials, or production endpoints in Git. Use GitHub Actions secrets and environment protection for release workflows when required.
