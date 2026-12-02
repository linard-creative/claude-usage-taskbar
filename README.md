# claude-usage-taskbar

A small tray app for Windows 11 and macOS that shows your Claude Pro plan usage
(the 5-hour session and the weekly limit) without opening Claude. Written in Rust.

It's standalone: download it and run it. There's no installer and nothing else to
set up, apart from being signed in to Claude Code (see Requirements).

<img src="docs/screenshot.png" alt="The usage panel: session at 94%, weekly at 13%, shown as orange pixel bars" width="338"> <img src="docs/screenshot-settings.png" alt="The settings window: display style, tray icon animation, notifications, and Start with Windows" width="428">

*The usage panel and the settings window, with sample data.*

## Features

- **Tray / menu bar icon**: shows your session percentage, taking turns with the
  Claude logo. The ring turns amber at 70% and red at 90%, using whichever
  limit (session or weekly) is higher.
- **Tooltip**: hover the icon to see both limits and when they reset.
- **Usage panel**: click the icon for a panel with pixel bars for the session and
  weekly limits, reset times, when the numbers were last updated, and a refresh button.
  Closes on Esc or when you click elsewhere. Follows light and dark mode.
- **Refresh limit**: a manual Refresh works once every 15 minutes, so it can't be
  spammed. While you wait, the button is disabled and shows "Refresh in 12 min";
  the right-click menu shows "Refresh (in 12 min)". Automatic updates still run
  every 5 minutes.
- **Three display styles**, picked in Settings:
  - Icon + tooltip
  - Icon + panel (default)
  - Strip on taskbar (Windows only): an always-visible strip left of the tray icons
    that hides during full-screen video or games. macOS has no taskbar strip;
    this option shows the usage as text next to the menu bar icon instead.
- **Notifications**: when a limit reaches your "Notify at" level (50–99%, default
  80%), and when a limit you'd passed resets. Each can be turned off.
- **Icon animation**: fade, switch, or off, with a hold time of 1–30 seconds.
- **Your own logo**: put `logo.png` in the config folder (see below). Without it,
  a simple asterisk is shown.
- **Start with Windows / Start at login**: tick it in the right-click menu.
- **Honest data**: updates every 5 minutes, right after start, and after the
  computer wakes up. If an update fails, the icon and bars go grey and show how
  old the numbers are; clear messages for signed out, expired login, rate
  limits, or no connection.
- **Knows when it's out of date**: if Anthropic changes the usage data or moves
  the endpoint, it says "Usage format changed — app needs an update" instead
  of retrying forever.
- **Keeps the login fresh**: Claude Code's login lasts about 8 hours. When it
  has expired, the app quietly starts Claude Code (hidden, at most once an hour)
  so Claude Code renews it: first `claude auth status`, which sends no message,
  then a one-word prompt to Haiku if that wasn't enough. If that can't help,
  you see "Open Claude Code to refresh your login".
- **Light and safe**: near-zero CPU when idle, only one copy runs at a time.
  It only *reads* Claude Code's login, never changes it itself, and sends it
  only to `api.anthropic.com`.

Right-click menu: Refresh · Settings… · Start with Windows · Quit.

## Download

Get the latest version from the Releases page on GitHub:

- **Windows**: `claude-usage-tray-windows-x64.exe`. Run it; there's nothing to
  install. The app isn't code-signed, so Windows SmartScreen may warn: click
  **More info → Run anyway**.
- **macOS** (Apple silicon and Intel): `Claude-Usage-macOS.zip`. Unzip it and move
  `Claude Usage.app` to Applications. The app isn't notarized by Apple, so the
  first open is blocked: open **System Settings → Privacy & Security** and click
  **Open Anyway**.

## Requirements

- Claude Code installed and signed in with your Claude Pro account (the app uses
  its login). The Claude desktop app keeps its own login, which the app can't
  use: you need the `claude` command line tool (or the VS Code extension).
- For the automatic login renewal, `claude` installed with the standard
  installer (`~/.local/bin`) or on your PATH.
- [Rust](https://rustup.rs) to build it.

## Build and run

```
cargo build --release
```

Then run `target\release\claude-usage-tray.exe` (Windows). On macOS, run
`scripts/test-app.sh` to build the `.app` and open it, or `scripts/build.sh` to
only build it into `output/Claude Usage.app`.

## Making a release

Every push or merge to `main` runs the Build and release workflow
(`.github/workflows/release.yml`): it runs the tests and builds the Windows and
macOS apps. To publish a new version:

1. Set the new version in `Cargo.toml` (for example `0.2.0`) and add it to
   `CHANGELOG.md`.
2. Merge (or push) to `main`.
3. In about 10–15 minutes the workflow publishes release `v0.2.0` with both
   downloads and notes made from the commits. Follow it in the repository's
   **Actions** tab.

If a release for the version in `Cargo.toml` already exists, the workflow only
builds and tests; nothing is published.

## Files

Settings live in `settings.toml`, with your optional `logo.png` next to it:

- Windows: `%APPDATA%\claude-usage-tray\`
- macOS: `~/Library/Application Support/claude-usage-tray/`

After moving the app, untick and re-tick Start with Windows (Start at login on
macOS) so it points to the new place.

## Note

Usage comes from the same unofficial endpoint Claude Code's `/usage` uses, so it
may change without notice; the app then says it needs an update. Not affiliated
with Anthropic.
