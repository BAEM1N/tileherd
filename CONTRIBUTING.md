# Contributing

- `cargo test` and `cargo clippy -- -D warnings` must pass (CI runs them on Windows, macOS and Linux).
- Platform-independent logic goes in `src/core/`; OS code goes in `src/platform/<os>/`. See [docs/PLATFORMS.md](docs/PLATFORMS.md).
- UI text is Korean-first for now; English strings are welcome as a separate locale.
- Never commit screenshots that show real window titles or personal data.
