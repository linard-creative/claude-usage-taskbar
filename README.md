# claude-usage-taskbar

A small tray app for Windows 11 and macOS that shows your Claude Pro plan usage
(the 5-hour session and the weekly limit) without opening Claude. Written in Rust.

## Features

- **Tray / menu bar icon**: shows your session percentage, taking turns with the
  Claude logo. The ring turns amber at 70% and red at 90%, using whichever
  limit (session or weekly) is higher.
- **Tooltip**: hover the icon to see both limits and when they reset.
- **Usage panel**: click the icon for a panel with pixel bars for the session and
  weekly limits, reset times, when the numbers were last updated, and a refresh button.
  Closes on Esc or when you click elsewhere. Follows light and dark mode.
- **Three display styles**, picked in Settings:
  - Icon + tooltip
  - Icon + panel (default)
  - Strip on taskbar (Windows): an always-visible strip left of the tray icons
    that hides during full-screen video or games. On macOS: text in the menu bar.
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
- **Light and safe**: near-zero CPU when idle, only one copy runs at a time.
  It only *reads* Claude Code's login and sends it only to `api.anthropic.com`.

Right-click menu: Refresh · Settings… · Start with Windows · Quit.

## Requirements

- Claude Code installed and signed in with your Claude Pro account (the app uses
  its login).
- [Rust](https://rustup.rs) to build it.

## Build and run

```
cargo build --release
```

Then run `target\release\claude-usage-tray.exe` (Windows). On macOS, run
`scripts/test-app.sh` to build the `.app` and open it, or `scripts/build.sh` to
only build it into `output/Claude Usage.app`.

## Files

Settings live in `settings.toml`, with your optional `logo.png` next to it:

- Windows: `%APPDATA%\claude-usage-tray\`
- macOS: `~/Library/Application Support/claude-usage-tray/`

After moving the app, untick and re-tick Start with Windows (Start at login on
macOS) so it points to the new place.

## Note

Usage comes from the same unofficial endpoint Claude Code's `/usage` uses, so it
may change without notice. Not affiliated with Anthropic.
