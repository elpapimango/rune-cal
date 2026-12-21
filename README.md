# rune-cal

A read-only calendar panel for Windows 11, built with [Rune](https://github.com/anomalyco/rune) (GPU-rendered, pre-release).
It is modelled on the Microsoft 365 Calendar companion: a small window you open from the taskbar to see
your day, week, month or agenda. It shows calendars from iCal links, CalDAV accounts and RSS/Atom feeds, and never
edits them.

| | Dark | Light |
|---|---|---|
| Day | ![Day, dark](docs/screenshots/day-dark.png) | ![Day, light](docs/screenshots/day-light.png) |
| Week | ![Week, dark](docs/screenshots/week-dark.png) | ![Week, light](docs/screenshots/week-light.png) |
| Month | ![Month, dark](docs/screenshots/month-dark.png) | ![Month, light](docs/screenshots/month-light.png) |
| Agenda | ![Agenda, dark](docs/screenshots/agenda-dark.png) | ![Agenda, light](docs/screenshots/agenda-light.png) |
| Settings | ![Settings, dark](docs/screenshots/settings-dark.png) | ![Settings, light](docs/screenshots/settings-light.png) |

(The screenshots use made-up sample events, rendered with `--snap`.)

Design: `docs/superpowers/specs/`. Plan: `docs/superpowers/plans/`.

## Build and run

    cargo run -p rune-cal                         # open the window
    cargo run -p rune-cal -- --snap snaps/a.png   # render headless to a PNG (add --scale 1 --theme dark|light)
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

## Using it

- **Add calendars** (More menu, Settings, Calendars): a *calendar link* (an iCal address: Google's secret address,
  Microsoft 365's published link, any `.ics`/`webcal://`), a *CalDAV account* (iCloud with an app-specific password,
  Nextcloud, Fastmail: every calendar in the account appears, each with its own colour and name) or a *news feed*
  (RSS or Atom; each item is an all-day entry on its publication date).
- **Secrets:** addresses, user names and passwords are stored only in Windows Credential Manager (`rune-cal:source-<id>`).
  `sources.toml` in `%LOCALAPPDATA%\rune-cal` holds names, colours and intervals, never an address.
- **Views:** Day (zoom with Ctrl + wheel, 5 to 60 minutes per row), Week (work week or full week), Month, Agenda; search box
  in the header; week numbers and first day of the week in Settings.
- **Reminders:** Settings, Reminders. "Calendar's own" uses each event's alarms (my times when it has none), "My times" ignores
  them, "Off" silences. Toasts show title, time and place with a Join button for Teams/Zoom/Meet links.
- **Links** open through the Windows association. Only web, mail, phone, Teams and Zoom addresses are opened; anything else is refused.
- **When it loses focus** (Settings, Window): stay open, minimize, or close to tray (no taskbar button; the tray icon,
  Win+1 or the pinned button brings it back). Pin keeps it open in every case.
- **Colour items by** (Settings, Appearance): status (busy blue, tentative amber, free green, out of office purple) or calendar.
- **Proxy** (Settings, Calendars): as Windows is set (setup script, automatic detection or manual proxy) or none.
  `rune-cal --print-proxy https://outlook.office365.com` shows the choice. A proxy that needs a sign-in is not supported.
- **Version:** at the bottom of Settings, or `rune-cal --version`.
- **Start with Windows** (Settings, Window) writes `HKCU\...\Run\rune-cal` and starts minimized.

Render a screen headless: `cargo run -p rune-cal -- --snap snaps/x.png [--scene agenda|week|month|picker|menu|settings|sources|res15|res10|res60|monday] --theme dark|light`
(snapshots always use the sample calendar, never real data). `--fake` runs the window on the sample calendar.

## Known limits (v1)

- View only: no creating or editing events, no OAuth (Microsoft 365 works through its published iCal link).
- CalDAV: visibility is per account, not per calendar; the whole calendar is downloaded when its tag changes (no time-range filter);
  the server address must be https (plain http only for localhost).
- Reminder override per calendar exists in the engine but has no screen yet.
- RSS entries have no time of day; an item's link is only offered as "Join" when it is a Teams, Zoom or Meet address, otherwise it is shown as text.
- Week view uses the selected day's row spec for every column; Week and Month hide the week strip.
- No tooltips (Rune has none); the Join button's accessible label carries the address.

## Not yet verified on a real machine (owner hand checks)

- [ ] taskbar click and Win+1 open/close, Alt+Tab, Snap, Mica, focus loss and close behaviour, tray icon and menu, window position above the pinned button
- [ ] app icon in the taskbar and tray; menus close on an outside click in the real window
- [ ] `msteams:` / `zoommtg:` open the apps (if new Teams ignores `msteams:`, turn off "Open Teams and Zoom in their apps")
- [ ] toast reminders: an event 6 minutes ahead gives both toasts with the window minimized; the Join button and a click on the toast
- [ ] start with Windows: toggle the switch, check the Run key, sign out and in
- [ ] CalDAV against iCloud or Nextcloud with a real account
- [ ] adding the real Microsoft 365 link in the app (never put it in the repo, a config file or a log)

## License

[MIT](LICENSE)
