# rune-cal

A read-only calendar panel for Windows, written in Rust with the Rune UI framework.

## Version

Every push or merge to `master` raises the version in the workspace `Cargo.toml`: the last number for fixes, the middle
one for new features. Build once after changing it so `Cargo.lock` follows, and commit both. The version shows at the
bottom of Settings and in `rune-cal --version`.

## Checks

`CARGO_TARGET_DIR=target-dev` (a running copy locks `target`):
`cargo test --workspace --features rune-cal-core/fake` and
`cargo clippy --workspace --all-targets --features rune-cal-core/fake -- -D warnings`.

## Privacy

Never run the app without `--fake` while developing (it would fetch the owner's calendars). Calendar addresses are
secrets: only in Windows Credential Manager, never in the repo, logs or error messages. Screenshots and test data use
made-up names.
