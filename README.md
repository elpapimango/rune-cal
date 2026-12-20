# rune-cal

A read-only calendar panel for Windows 11, built with [Rune](https://github.com/anomalyco/rune).
Design: `docs/superpowers/specs/`. Plan: `docs/superpowers/plans/`.

## Build and run

    cargo run -p rune-cal                         # open the window
    cargo run -p rune-cal -- --snap snaps/a.png   # render headless to a PNG
    cargo run -p rune-cal -- --tree snaps/t.json  # dump the element tree
    cargo test --workspace

Rune is pinned to `dev` rev `e4fb82817c21cc588fb3e358fd97b700a3b9e56b` (workspace `Cargo.toml`). It uses
edition 2024; the installed stable toolchain (1.100) builds it, so there is no `rust-toolchain.toml`.
First build takes about 10 minutes.

## Taskbar checklist (Task 3, filled in by hand)

(see below once Task 3 is done)
