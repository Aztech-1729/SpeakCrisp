# Contributing to SpeakCrisp

Check [SpeakCrisp Issues](https://github.com/Aztech-1729/SpeakCrisp/issues) before reporting a bug. Include the app version, operating system, selected model, and reproduction steps. Relevant logs can help. Remove private dictated text before sharing logs.

Follow [BUILD.md](BUILD.md) to run the app. Keep pull requests focused and describe how you verified the change.

```sh
bun run format:check
bun run lint
bun run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets
cargo test --manifest-path src-tauri/Cargo.toml
```

Translations live in `src/i18n/locales`. Keep the keys and placeholders from the English source, then run `bun run check:translations`.
