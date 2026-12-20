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

## Taskbar checklist (Task 3)

Checked by script on a real window (debug build, Windows 11):

- [x] top-level window with caption, minimize, maximize, size box and system menu styles
- [x] `WS_EX_APPWINDOW` set, not a tool window, so it has a taskbar button
- [x] minimize and restore work (`ShowWindow`)
- [x] rounded corners and thin border, light and dark themes render (see `snaps/` when built)

Still to confirm by hand (a script cannot click the real taskbar):

- [ ] clicking the pinned taskbar button minimizes the active window and restores a minimized one
- [ ] Win+1 (or the pinned position) does the same
- [ ] Alt+Tab lists it; Win+arrow snapping works
- [ ] Mica shows through when the window is focused (Windows 11 22H2 or later)

Notes: no caption buttons are drawn (`Titlebar::controls(false)`), like the Microsoft companion; Rune still installs the custom frame, so Snap, Alt+Space and taskbar minimize/restore keep working. Quit and minimize live in the "..." menu (Task 5).
`crates/rune-cal/build.rs` raises the main-thread stack to 16 MiB because Rune's debug builds overflow
the default 1 MiB.

## Spike notes (Task 4)

Render the screens headless: `cargo run -p rune-cal -- --snap snaps/x.png [--scene agenda|picker|menu|res15|res10|res60|monday] --theme dark|light`.
Zoom: Ctrl + mouse wheel (keeps the time under the pointer fixed), the +/- buttons or Ctrl +/- (5, 10, 15, 20, 30, 60 minutes per row). Not yet: recurring icon, Join button,
search, Week/Month views, real settings.

## Hand checks
- msteams:/zoommtg: rewrites not yet checked on a real machine (default setting: see settings).

