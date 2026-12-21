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
- Week numbers, and a configurable first day of the week (Sunday or Monday). Only the work week (Monday to Friday) shows by default; weekends are a setting.
- Modern window: Windows 11 Mica/Acrylic backdrop, rounded corners, thin border,
  custom (frameless) title bar, in the style of the Claude Code window on Windows.
- Opens instantly from a disk cache and works offline; refreshes in the background.
- Many calendars at once: several sources, and several calendars inside one
  source (a CalDAV account usually has more than one), each with its own name,
  colour and visibility.
- Toast reminders for events (see "Reminders").
- Configurable: how often to poll, what happens when the window loses focus,
  and how much of the day the timeline shows and at what resolution.
- Links open with the Windows default handler (see "Links").

## Non-goals (v1)

- Creating or editing events, invitations and RSVP.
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
- New standalone git repo at a new `rune-cal` directory, separate from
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
- Window behaviour: a taskbar app, like the Microsoft 365 companion. See
  "Taskbar behaviour, focus loss and closing". A small spinner next to the date
  title shows while a refresh is running (the reference has one).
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

### Multiple calendars

- Any number of sources. A source can expose several calendars (CalDAV lists
  them; an iCal feed is one). Each calendar has a name, colour and a visible
  on/off switch, and can override the source's refresh and reminder settings.
- The calendars are merged in every view. A filter in the "..." menu or date
  picker shows or hides each calendar. Colours come from the calendar, and the
  owner can change them.

### Polling

- Setting: how often to check for changes, as a global default with an optional
  override per source. Choices from every 1 minute up to every 24 hours, plus
  "manual only"; the menu also has "Refresh now". Default: 15 minutes (my call).
- Use conditional requests (ETag, Last-Modified, CalDAV sync tokens or ctag)
  where the server supports them. Failed refreshes keep showing cached data and
  show a small "last updated / failed" status, with backoff on errors.

## Reminders

- Windows toast notifications (Rune has a `rune-notify` crate; the builder
  checks whether it fits).
- Defaults (my call, matching the owner's example): a toast 5 minutes before an
  event starts and another when it starts. All-day events do not notify by
  default.
- Where the calendar data has its own alarms (iCal VALARM), use them. Whether
  the owner's Microsoft 365 feed carries any alarms was not checked; published
  Exchange feeds often have none, so the defaults matter.
- Overrides, from most to least specific: a setting per calendar, then the
  global setting. Each level can be "use the calendar's own alarms" (the
  default), "use my rules instead" (a list of offsets such as 5 min before and
  at start) or "off". No per-event override in v1.
- A toast shows the title, time and location and has a Join button when the
  event has a meeting link; clicking it brings the panel forward on that event.
- Each reminder fires once. The app remembers what it has fired, so a restart
  or a refresh does not repeat it, and an event that moves gets a fresh reminder.
- Toasts need the app to be running, so the window is never closed by default:
  it is minimized and the process keeps running (see below). There is a "Start
  with Windows" setting that starts it minimized. If the owner quits the app, no
  reminders fire until it runs again.
- Windows toasts from an unpackaged desktop app need an app identity (an
  AppUserModelID registered through a Start-menu shortcut); the builder handles it.

## Links

- A link in an event (the meeting link, a URL in the location or description,
  the Join button) opens with the standard Windows association (ShellExecute),
  so what happens is what the owner has set up in Windows.
- Event text comes from other people, so only a short list of schemes opens:
  `https`, `http`, `msteams`, `zoommtg`, `mailto`, `tel`. Anything else (`file:`
  and so on) is shown as text and never launched. A link is shown in full or in
  a tooltip before opening, so the owner can see where it goes.
- Teams and Zoom: a Teams meeting address is an `https` link and a browser would
  take it. My call: rewrite it to the app's own scheme (`msteams:` / `zoommtg:`)
  so the app opens, under a setting "Open Teams and Zoom links in their app"
  (default on). The builder must check on a real Windows machine that this works
  with new Teams.

## Taskbar behaviour, focus loss and closing

From the owner: the Microsoft 365 companion is not a tray app. It is pinned to
the taskbar and opens and closes from its taskbar icon, and with the icon first
on the taskbar Win+1 does the same. rune-cal works the same way, with a tray icon as well (owner request
2026-12-20: it keeps the app reachable even if the button is unpinned). There is no
global hotkey in v1.

- rune-cal is an ordinary app with a taskbar button. The owner pins it, and
  clicking the button, or Win+N for its position, opens it when it is minimized,
  minimizes it when it is active, and launches it when it is not running. This is
  standard Windows taskbar behaviour; rune-cal needs no special hotkey code, but
  the window must be a normal top-level window that shows in the taskbar and
  honours minimize and restore (so the frameless custom window has to keep
  those behaviours).
- "Dismissed" means minimized, not hidden: the taskbar button and the running
  process stay, so reminders keep working and the next click is instant.
- Setting: when the window loses focus, "Stay open" or "Minimize". My call:
  default "Stay open". The pin toggle always wins; a pinned window never
  minimizes.
- Setting: what the close button (X) does, "Minimize" (default, needed for
  reminders) or "Quit". Escape minimizes.
- A second launch (for example from the Start menu) brings the running window
  forward instead of starting another copy.
- The window remembers its size and position. On first run it opens near the
  bottom of the screen above the taskbar, like the reference. (My call.)

## Day timeline: zoom and visible range

- Resolution = minutes per grid row, chosen from 5, 10, 15, 20, 30, 60. Smaller
  means more zoomed in. Each row has a fixed minimum height, so a smaller number
  gives a taller hour. My proposal: default 30.
- Zoom in and out with Ctrl + mouse wheel, Ctrl + plus/minus, and buttons in the
  view menu; each step moves to the next resolution. Pinch where the device
  supports it. Zooming keeps the time under the pointer in place.
- Visible range: the day starts and ends at hours the owner sets (for example
  08:00 to 18:00), or "all 24 hours". Events outside the range stay reachable by
  scrolling, and a thin marker shows that earlier or later events exist.
- The timeline opens scrolled to the current time (or the first event on another
  day). Both settings are remembered.
- The Week view uses the same zoom and range.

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
  pin toggle and single-instance handling. Talks to the core through a small interface so the
  spike can plug in a fake provider.

### Build order

1. UI spike: window chrome, Mica backdrop, both themes, Day and Agenda views
   and the week strip, all on fake events. Checked by rendering PNGs headlessly
   and by looking at the real window.
2. Core: model, iCal parsing, recurrence, cache, with tests (including DST and
   recurrence-exception cases).
3. Wire them together; add polling, CalDAV, RSS, then Week and Month views, week
   numbers, reminders and settings. The zoom, visible range and focus-loss
   behaviour belong in the spike (step 1) because they shape the Day view and
   the window.

### Week numbers and first day of week

- Setting: first day of week = Sunday or Monday.
- Setting: week numbering = ISO 8601 (weeks start Monday, week 1 has the first
  Thursday) or US (week 1 contains Jan 1). My proposal: default ISO when the
  first day is Monday, US when Sunday.
- Week numbers show in the month grid (a "W" column) and as a label in the week
  strip header.

### Work week (owner request 2026-12-20)

- Only the work week shows: Monday to Friday. This is the default, with a setting
  "Show weekends" (off by default) that brings back Saturday and Sunday.
- It applies to the week strip, the date picker, and the Week and Month views.
  Without weekends the week always starts on Monday, whatever the first-day setting
  says; the first-day setting matters when weekends are shown, and for US week
  numbers (the number is that of the first-day week containing the Monday).
- A Saturday or Sunday can still be selected (for example "Today" on a weekend,
  or from a link). The Day and Agenda views show that day, and the week strip
  shows the work week that follows it with nothing highlighted. My call.

### Themes

Light, dark and follow-system, from Rune's theme tokens. Calendar colours must
stay readable in both.

## Calls I made (not agreed with the owner)

- Windows 11 only.
- Default size about 420 x 720; taskbar-button behaviour, pin toggle and no
  tray icon as above.
- Week and Month views added to the reference's Day and Agenda.
- RSS items become all-day entries.
- Default week numbering follows the first-day setting as above.
- Credentials in Windows Credential Manager.
- Default poll 15 minutes; default reminders 5 minutes before and at the start;
  no reminders for all-day events.
- Default focus-loss behaviour is "Stay open"; the close button minimizes.
- Default timeline resolution 30 minutes.
- Only the schemes listed under "Links" are opened; Teams and Zoom links are
  rewritten to their app schemes by default.

## Left to the builder

- Which crates to use for iCal parsing, recurrence rules, time zones and HTTP
  (candidates: `icalendar` or `ical`, `rrule`, `jiff` or `chrono-tz`; and Rune's
  own `rune-http` if it is usable outside Rune).
- The exact list of poll intervals, cache format and on-disk locations.
- Which toast mechanism to use, and the Windows app identity it needs.
- Whether the Teams and Zoom scheme rewrite works with the owner's installed apps.
- Whether search ships in v1 or comes right after.
- The settings screen layout, and how the frameless window keeps normal
  taskbar minimize/restore behaviour.
- How Rune is pinned and which toolchain is used.

### Tray icon (owner request 2026-12-20)

- A tray icon is always present: a click shows the panel (above the taskbar) or
  minimizes it; the menu has "Show or hide rune-cal" and "Quit". The taskbar button
  stays the main way in; the tray is the second one. Quit exists here and in the
  "..." menu; closing the window never quits.
- Opening position: the window opens above the taskbar button, found through
  Windows UI Automation, so the pointer never has to be on it and is never moved;
  the pointer position is only a fallback, and the screen centre the last one.
- A setting to hide the tray icon is my call: not in v1 (one more setting to
  test); cost if wrong: an icon the owner cannot remove.
