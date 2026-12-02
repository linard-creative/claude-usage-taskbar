# Changelog

Everything built into the Claude usage tray, newest first. Dates are when the
change landed on `main`. Milestones (M1–M7) are tracked in
[docs/milestone.md](docs/milestone.md).

## 2026-12-02

### Changed (release)
- The macOS app is now universal: one `Claude-Usage-macOS.zip` runs on Apple
  silicon and Intel Macs. `scripts/build.sh` builds both and joins them with
  `lipo`, so the first build after this change takes about twice as long.

### Added
- **Automatic login renewal.** Claude Code's login lasts about 8 hours. When it
  has expired, the app starts Claude Code hidden so Claude Code renews it:
  first `claude auth status` (sends no message), then `claude -p hi --model
  haiku` if that wasn't enough. At most once an hour, stopped after 60 s. The
  app itself still only reads the login.
- **Refresh limit.** A manual Refresh works once every 15 minutes, from the
  flyout and the right-click menu alike. While waiting, the flyout button is
  disabled with a "Refresh in 12 min" line under "Updated", and the menu item
  is greyed out as "Refresh (in 12 min)". Automatic updates still run every
  5 minutes.

### Changed
- "Usage format changed — app needs an update" now also shows when the usage
  endpoint is moved or removed (404/410) or rejects the request (400). Before,
  those showed "Couldn't reach Anthropic" and retried forever.
- README covers the new features, and that the Claude desktop app's login
  can't be used (the `claude` command line tool or VS Code extension is needed).

### Added (release)
- **Build and release workflow.** Every push to `main` runs the tests and
  builds the Windows `.exe` and the macOS (Apple silicon) `.zip`. When
  `Cargo.toml` has a version with no release yet, it publishes release
  `v<version>` with both downloads.

## 2026-11-18

### Added
- **Per-model weekly limits (M7).** A "Weekly, <model>" bar per model in the
  flyout and a line per model in the tooltip. The icon color and notifications
  still follow only the session and weekly limits.
- Clicking the taskbar strip opens the flyout; the strip shows a border on hover.
- Refresh loading state: the refresh icon spins for 1.5 s after a click.

## 2026-11-17

### Added
- **Settings redesign (M6).** The settings window in the pixel matrix look:
  groups, pick-one buttons, LED switches, −/+ hold time, and a "Notify at" cell
  bar you can click, drag, or move with the arrow keys.
- **macOS support (M5).** Menu bar icon, "Text in menu bar" style, login read
  from the Keychain (falling back to the credentials file), Start at login, no
  Dock icon. `scripts/test-app.sh` builds, signs and opens the app;
  `scripts/build.sh` builds it into `output/`.
- **Pixel matrix design (M4).** Matrix bars and dot-matrix numerals in the
  flyout, grey cells when an update fails, a sweep when the flyout opens, and
  the strip as two-row pixel bars.
- **Notifications (M3).** When a limit reaches "Notify at" (50–99%), and when a
  limit you'd passed resets. Each can be turned off.
- **Display styles (M2).** Icon + tooltip, icon + panel, or a strip on the taskbar.
- **First version (M1).** Tray icon with the session percentage taking turns
  with the Claude logo (fade, switch, or off), amber/red ring at 70%/90%,
  tooltip with both limits, flyout with both limits and Refresh, settings
  window, Start with Windows, your own `logo.png`. Updates every 5 minutes
  (15 after a rate limit) and after waking from sleep; only one copy runs;
  clear messages for signed out, expired login, rate limits and no connection.

### Fixed
- macOS menu bar icon size.
- Settings controls needed two clicks; the "Notify at" bar had no click area.
- Notifications: warn at start when already above "Notify at", and use modern
  Windows notifications (tray balloons were dropped under Do Not Disturb).
- The strip survives Win+D and comes back when Windows hides it.
- Tray icon goes grey while rate-limited.
