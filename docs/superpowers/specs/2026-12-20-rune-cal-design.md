# rune-cal: design

Date: 2026-12-20. Status: draft for approval.

## Intent and why

A calendar companion for Windows, built with Rust and the Rune UI framework
(github.com/anomalyco/rune, pre-release). The owner likes the Microsoft 365
Calendar companion app (a narrow panel next to your work) and Microsoft is
retiring the companion apps. rune-cal replaces it with one that pulls from the
calendars the owner already has (iCal feeds, CalDAV/WebDAV, RSS; Google, Apple
and so on). It is also the owner's first real try of Rune, so the experience of
using Rune is part of the point.

## Goals

- Read-only calendar viewer (v1). No creating, editing or deleting events, no
  write-back to any source.
- Looks and behaves like the M365 Calendar companion (reference screenshots
  were supplied by the owner; see "Look" below).
- Pulls from several sources at once, merged, each with its own name and colour.
- Light and dark theme (light, dark, follow system).
- Week numbers, and a configurable first day of the week (Sunday or Monday).
- Modern window: Windows 11 Mica/Acrylic backdrop, rounded corners, thin border,
  custom (frameless) title bar, in the style of the Claude Code window on Windows.
- Opens instantly from a disk cache and works offline; refreshes in the background.

## Non-goals (v1)

- Creating or editing events, invitations, RSVP, reminders and notifications.
- Google or Microsoft OAuth sign-in flows. (Google is read through its secret
  iCal address; iCloud through CalDAV with an app-specific password.)
- macOS, Linux, mobile and web builds. Windows 11 only. (Rune supports the
  others; we do not test or design for them.)
- Search is in the reference UI; it is a "should" for v1, not a "must" (see
  Open for the builder).

## Anti-goals

- Calendar logic that is wrong. Recurrence, exceptions and time zones must be
  right; a pretty panel that shows an event on the wrong day is a failure.
- A UI shaped around fake data, or data code tangled into UI code.
- Credentials stored in plain text.

## Constraints

- UI framework is Rune, pinned to a `dev` git rev (Rune says `dev` is never
  rewritten). Rune is pre-release and its API may change; pin and bump
  deliberately. Its rust-toolchain pins 1.99.1; the owner has 1.100.
- Windows: MSVC toolchain.
- New standalone git repo at `rune-cal`, separate from
  retroclawd and the other folders in that workspace.

## The owner's work calendar (checked 2026-12-20)

The owner wants their Microsoft 365 work calendar in rune-cal, and its
organisation does publish an iCal link, so no Microsoft sign-in is needed in v1.
Fetching that link returned HTTP 200, `text/calendar`, about 6 MB, produced by
"Microsoft Exchange Server 2010" (METHOD:PUBLISH). It holds about 2,030 events,
100 recurrence rules, about 900 single-occurrence overrides (RECURRENCE-ID) and
11 VTIMEZONE blocks. This is the real-world test case and shapes the core:

- Time zones are Windows names ("Central Standard Time", "Central Standard Time
  (Mexico)", "Central Europe Standard Time"), not IANA names. The core needs a
  Windows-to-IANA mapping (the CLDR `windowsZones` table) and should fall back
  to the VTIMEZONE rules in the file. Note "Central Standard Time" (US) and
  "(Mexico)" differ in daylight saving rules.
- Recurrence with many exceptions is the norm, not an edge case.
- 6 MB each refresh: use conditional requests (ETag / Last-Modified) when the
  server supports them, parse off the UI thread, and keep a parsed cache so
  startup does not re-parse.
- The URL is a secret (anyone with it can read the calendar). It is stored in
  Windows Credential Manager, never in the config, the repo, logs or tests.
  Tests use a small synthetic file with the same shape (Windows time zone names,
  RECURRENCE-ID overrides), not the owner's data.
- Teams join links appear in the event body and location; the "Join" button
  reads them from there.

## Look and behaviour (from the owner's screenshots of the M365 companion)

A narrow dark panel, default about 420 x 720, resizable.

- Title row: app icon and "rune-cal" (the reference says "Calendar - Microsoft
  365 app"), a "..." menu.
- Search box "Search for a calendar event".
- Date title ("Monday, Dec 21" with a chevron): click opens a month-grid date
  picker. The reference grid has no week numbers; rune-cal adds a week-number
  column there.
- Buttons: Today, a view dropdown (Day, Agenda; rune-cal adds Week and Month),
  and (in the reference) a "+" new-event button, which rune-cal omits in v1.
- Week strip: S M T W T F S with the selected day in an accent circle and today
  outlined; arrows step by week. The first day follows the setting.
- Day view: hour timeline, event blocks in the source colour (bold title, then
  subtitle and organizer), overlapping events side by side, a red now-line, a
  recurring-event icon. Narrow events collapse to a one-line pill.
- Agenda view: a heading such as "Tomorrow . Mon, December 21", an "Up next"
  tag, then rows: left colour bar, start time and duration, title, subtitle.
  Bar styles in the reference: solid (busy), outlined (free), hatched
  (tentative), crossed (out of office). iCal carries TRANSP and STATUS, so
  rune-cal maps them the same way where the data allows.
- Window behaviour (the builder's brief, from the owner's screenshots): a
  normal resizable window with a pin-on-top toggle and a tray icon to show or
  hide it. This was my proposal; the owner did not object when shown it.
- A "Join" button on events with a meeting link (Teams, Zoom, Meet URL in the
  location or description), as in the reference.

## Sources

Each source has a name, a colour, an on/off switch and a refresh interval.

- iCal URL subscription (.ics over http/https). Covers Google's "secret address
  in iCal format" and Apple public calendars.
- CalDAV / WebDAV with username and password or app password (iCloud, Nextcloud,
  Fastmail and similar).
- RSS/Atom feed: each item becomes an all-day entry on its publish date. This is
  my reading of "rss" since RSS is not a calendar format; owner may correct it.
- Credentials, and any feed URL that is itself a secret (Google's secret
  address, Microsoft 365 publish links), go in the Windows Credential Manager,
  not in the config file.

## Approaches considered

1. **Two crates in a workspace (picked).** `rune-cal-core` (sources, parsing,
   recurrence, cache, queries) and `rune-cal` (the Rune UI). The data layer is
   testable without a window. Costs a little setup.
2. One crate with modules. Faster start; UI and data code tend to tangle, and
   Rune being pre-release makes that more costly. Rejected.
3. UI first with fake data, then real sources. Shows the look early but risks a
   UI shaped around fake data. Rejected as the whole plan, but kept as the
   build order.

The owner picked approach 1 with the UI spike first: the riskiest question is
whether Rune can do a frameless, rounded, Mica-backed window like the reference,
so that is built first with fake events, inside the two-crate structure.

## Design

### Crates

- `rune-cal-core`: no UI dependency. Owns:
  - the event model (UTC start/end or all-day dates, time zone, title,
    location, organizer, status, transparency, meeting link, source id,
    recurrence info);
  - source fetchers (iCal, CalDAV, RSS) and parsers;
  - recurrence expansion with exceptions and time zones;
  - the disk cache and refresh scheduling;
  - queries: events in a date range, up next, search, week number for a date
    given the first-day and numbering settings.
- `rune-cal`: the Rune app. Owns the window, theme, the views, settings screen,
  tray icon and pin toggle. Talks to the core through a small interface so the
  spike can plug in a fake provider.

### Build order

1. UI spike: window chrome, Mica backdrop, both themes, Day and Agenda views
   and the week strip, all on fake events. Checked by rendering PNGs headlessly
   and by looking at the real window.
2. Core: model, iCal parsing, recurrence, cache, with tests (including DST and
   recurrence-exception cases).
3. Wire them together; add CalDAV, RSS, then Week and Month views, week numbers
   and settings.

### Week numbers and first day of week

- Setting: first day of week = Sunday or Monday.
- Setting: week numbering = ISO 8601 (weeks start Monday, week 1 has the first
  Thursday) or US (week 1 contains Jan 1). My proposal: default ISO when the
  first day is Monday, US when Sunday.
- Week numbers show in the month grid (a "W" column) and as a label in the week
  strip header.

### Themes

Light, dark and follow-system, from Rune's theme tokens. Calendar colours must
stay readable in both.

## Calls I made (not agreed with the owner)

- Windows 11 only.
- Default size about 420 x 720; pin and tray behaviour as above.
- Week and Month views added to the reference's Day and Agenda.
- RSS items become all-day entries.
- Default week numbering follows the first-day setting as above.
- Credentials in Windows Credential Manager.

## Left to the builder

- Which crates to use for iCal parsing, recurrence rules, time zones and HTTP
  (candidates: `icalendar` or `ical`, `rrule`, `jiff` or `chrono-tz`; and Rune's
  own `rune-http` if it is usable outside Rune).
- Exact refresh intervals, cache format and on-disk locations.
- Whether search ships in v1 or comes right after.
- The settings screen layout, and the tray and hotkey details.
- How Rune is pinned and which toolchain is used.
