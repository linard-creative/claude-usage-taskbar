# Claude usage tray — design

Date: 2026-11-17
Status: approved 2026-11-17

## Intent

A small, personal Windows 11 tray app, written in Rust, that shows the owner's
Claude Pro plan usage (current 5-hour session and weekly limit) without opening
the Claude app. The owner is new to Rust and wants to build personal apps
without a deep dive into the language: Claude writes the code, the owner runs
and reviews it. Explanations stay short and practical.

## Goals (milestone 1)

- Tray icon that alternates between the session usage number and a Claude logo,
  so it is easy to spot and readable at a glance.
- Hover tooltip with both numbers and reset times.
- Click opens a flyout panel (Windows 11 style, like the Wi-Fi/volume flyouts)
  with two bars: current session and weekly, each with reset time, plus
  "updated N min ago" and a refresh button.
- Settings window for the icon animation.
- Low resource use: near-zero CPU when idle, small memory footprint.

## Non-goals (milestone 1)

- Notifications (milestone 3).
- Choosing between display styles A/C (milestone 2).
- Token or cost tracking from Claude Code's local logs; no fallback data source.
- Refreshing or managing the Claude login itself.
- Publishing/distributing the app.

## Anti-goals (a failure even if it "works")

- Writing to, or refreshing tokens in, Claude Code's credentials file. The app
  only ever reads it. Writing could break Claude Code's own login.
- Sending the access token anywhere other than `api.anthropic.com`.
- Showing stale or failed data as if it were current.
- Noticeable CPU use or wakeups while idle.

## Milestones

1. **This doc:** style B (tray icon + flyout), animation settings.
2. Selectable display style: A (tray icon + tooltip only), B, or C
   (always-visible strip floating over the taskbar).
3. Notifications (e.g. near a limit, limit reset).

## Constraints

- Windows 11 has no API for custom widgets inside the taskbar (deskbands were
  removed), so the app lives in the notification area (tray).
- No official public API for plan usage. The app uses the unofficial endpoint
  Claude Code's `/usage` uses; it can change without notice.
- The Claude logo is Anthropic's trademark. The owner supplies their own copy
  for personal use; the app does not bundle it.
- All-Rust, native (owner's requirement), for performance.

## Approaches considered

| Approach | Trade-off | Outcome |
|---|---|---|
| **Slint + `tray-icon`** | All Rust, small and fast, built-in Fluent style, live preview. Younger ecosystem; Mica/acrylic needs `window-vibrancy`. | **Chosen** — best fit for "Rust native, well designed, performant". |
| Tauri v2 | Easiest polished UI, but the UI is HTML/CSS in a WebView2, heavier on memory. | Rejected — not all-Rust native. |
| Raw Win32 via `windows-rs` | Most native and smallest, but the flyout must be hand-drawn or WinUI fought from Rust. | Rejected — too much work for the design goal. |
| egui / iced | Quick to start, but look like dev tools, not Windows. | Rejected. |

## Data source

- **Credentials:** `%USERPROFILE%\.claude\.credentials.json`, read fresh on every
  poll (Claude Code rotates the token). Relevant fields (confirmed on the
  owner's machine): `claudeAiOauth.accessToken` (string),
  `claudeAiOauth.expiresAt` (Unix epoch, milliseconds).
- **Endpoint:** `GET https://api.anthropic.com/api/oauth/usage` with headers
  `Authorization: Bearer <accessToken>` and `anthropic-beta: oauth-2025-04-20`.
  Expected response contains `five_hour` and `seven_day` objects, each with
  `utilization` (percent, 0–100) and `resets_at` (ISO 8601 timestamp, may be
  null). **Not verified yet** — first build step is to call it once and save a
  real response as a test fixture; adjust field names to what comes back.
  Parse leniently: ignore unknown fields, treat missing ones as "unknown".
- **Polling:** every 5 minutes, plus on the flyout's refresh button and right
  after startup. Not configurable in milestone 1. On HTTP 429, wait 15 minutes
  before the next try.

## What the user sees

### Tray icon

```
[ 42 ] --fade--> [ logo ] --fade--> [ 42 ] ...
```

- **Number state:** session percentage (integer) inside a ring.
- **Ring color:** neutral below 70%, amber 70–89%, red 90% and up.
  *Builder's call (made in this doc):* the color follows whichever of the two
  limits is higher, so a nearly-full weekly limit isn't hidden behind a low
  session number. The number itself is always the session.
- **Logo state:** the owner's logo image, `logo.png` in the app's config folder.
  If missing, draw a simple neutral asterisk instead.
- **Animation** (from settings): `fade` (default; ~8 frames over ~300 ms),
  `switch` (hard swap), or `off` (number only). Hold time per state: default
  3 s, range 1–30 s.
- **Error state:** an icon with `!` instead of a number (no animation) when
  there is no data at all.

### Tooltip

`Session 42% · resets in 2h 13m` / `Weekly 18% · resets Mon 09:00`
(or the error message).

### Flyout (click on tray icon)

```
+------------------------------+
| Current session          42% |
| [========            ]       |
| Resets in 2h 13m             |
|                              |
| Weekly                   18% |
| [===                 ]       |
| Resets Mon 09:00             |
|------------------------------|
| Updated 1 min ago   [refresh]|
+------------------------------+
```

- Borderless, always on top, not shown in the taskbar, opened just above the
  tray icon (`tray-icon` reports the click position/icon rectangle), kept
  fully on screen.
- Closes when it loses focus or on Esc.
- Windows 11 Fluent look; follows system light/dark mode. Mica/acrylic
  background via `window-vibrancy` is nice-to-have, not required.
- Reset times: relative ("in 2h 13m") when under 24 h, otherwise local day and
  time ("Mon 09:00").

### Right-click menu

Refresh · Settings… · Start with Windows (checkbox) · Quit

### Settings window

Animation style (fade / switch / off), hold time (seconds). Saved on change.

## Error and edge states

| Situation | Icon | Flyout / tooltip |
|---|---|---|
| Credentials file missing or unreadable | `!` | "Sign in to Claude Code to see usage" |
| `expiresAt` in the past, or HTTP 401 | `!` | "Open Claude Code to refresh your login" |
| Network error / 5xx with earlier data | last values, ring grey | last values greyed, "Couldn't update — last updated 12 min ago" |
| Network error with no earlier data | `!` | "Couldn't reach Anthropic. Retrying in 5 min" |
| 429 | unchanged | "Rate limited — retrying in 15 min" |
| Unexpected response shape | `!` | "Usage format changed — app needs an update" |

Never show a number without its "updated" time in the flyout.

## Settings and files

- Folder: `%APPDATA%\claude-usage-tray\` (via `dirs::config_dir()`).
- `settings.toml`: `animation = "fade" | "switch" | "off"`, `hold_seconds = 3`.
  Missing/invalid file → defaults, and rewrite on next save.
- `logo.png`: owner-supplied, optional.
- "Start with Windows" state lives in the registry Run key (via `auto-launch`),
  not in `settings.toml`.

## Libraries

| Job | Crate |
|---|---|
| UI (flyout, settings) | `slint` (Fluent style) |
| Tray icon + right-click menu | `tray-icon` (+ its `muda` menus) |
| HTTP | `ureq` |
| JSON / settings | `serde`, `serde_json`, `toml` |
| Config folder | `dirs` |
| Drawing icon frames | `tiny-skia` + `ab_glyph` (bundle one small font, e.g. Inter or Segoe-like OFL font) |
| Load logo PNG | `png` or `image` (png feature only) |
| Start with Windows | `auto-launch` |
| Optional backdrop | `window-vibrancy` |

## Structure (suggested)

- `main.rs` — single-instance check (named mutex; second copy exits), creates
  tray, Slint windows, timers, runs Slint event loop on the main thread
  (`tray-icon` needs a Win32 message loop on its thread; Slint's provides it).
- `usage.rs` — read credentials, call endpoint, parse into
  `Usage { session: Limit, weekly: Limit }` / error enum. Pure parsing kept
  separate from I/O so it can be unit-tested against fixtures.
- `icon.rs` — render number/logo/error frames as RGBA, build fade frames.
  Re-render only when data or settings change; the animation timer only swaps
  pre-built icons.
- `settings.rs` — load/save `settings.toml`.
- `ui/*.slint` — flyout and settings window.
- Polling runs on a background thread; results go to the UI thread via
  `slint::invoke_from_event_loop`. Tray/menu events reach Slint the same way.

## Testing

- Unit tests: response parsing (real saved fixture + missing/extra fields),
  ring color thresholds, reset-time formatting, settings defaults on bad input.
- Manual check: icon readable at 100%, 150%, 200% display scaling; flyout
  position with taskbar at bottom; light and dark mode; error states by
  renaming the credentials file temporarily (owner does this, not the app).

## Calls made while reviewing this doc (owner: check these)

- No installer: `cargo build --release` and run the exe; "Start with Windows"
  points at wherever the exe lives.
- Only `five_hour` and `seven_day` are shown. Other limits the endpoint may
  return (e.g. per-model weekly limits) are ignored in milestone 1.
- At 100% the icon shows `100` in a smaller font rather than truncating.

## Left to the builder

- Exact icon sizes per DPI (render at the system small-icon size, e.g.
  `GetSystemMetrics(SM_CXSMICON)`, or a fixed 32 px and let Windows scale —
  pick whichever looks sharper).
- How to hook focus-loss and hide-from-taskbar in Slint (likely via its winit
  backend's window attributes / event access).
- Font choice for the icon number, exact colors, spacing, flyout width.
- Logging (if any) and its location.
