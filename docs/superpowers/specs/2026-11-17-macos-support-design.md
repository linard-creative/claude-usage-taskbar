# macOS support — design

Date: 2026-11-17
Status: approved 2026-11-17
Builds on: [2026-11-17-claude-usage-tray-design.md](2026-11-17-claude-usage-tray-design.md)

## Intent

The owner wants the tray app to run on their own Mac as well as on Windows 11:
the same usage numbers, flyout, settings and notifications, living in the macOS
menu bar. It is for the owner's own use only. Claude writes the code; the owner
builds and runs it on the Mac and does the checks there.

## Goals

- One codebase that builds and runs on both Windows 11 and macOS.
- On macOS: a menu bar icon (same number ↔ logo animation, grey on failure),
  a tooltip, a flyout, a settings window, notifications, Start at login, and only
  one copy running.
- The Windows app keeps behaving and looking exactly as it does today.
- One command on the Mac that builds the app and starts it.

## Non-goals

- Signing with an Apple developer account, notarizing, a DMG or any download
  page. It's for one Mac. (Ad-hoc signing, which needs none of that, is used;
  see Building.)
- A Finder/Dock icon for the app bundle (`.icns`). Finder shows the generic app
  icon, and the app never shows in the Dock.
- Linux.
- A Mac version of the `usage-fixture` skill. The saved fixture already exists.
- Pixel bars in the menu bar. The menu bar only shows plain text.

## Anti-goals

- Anything that writes, refreshes or copies Claude Code's login, on either OS.
- The token appearing in logs, errors, fixtures or the terminal on the Mac.
- A Windows regression: any change to how the Windows app looks or works.
- A Dock icon or a Cmd-Tab entry on the Mac.

## Constraints

- Claude Code on macOS stores its login in the **Keychain** (service
  `Claude Code-credentials`), not in `~/.claude/.credentials.json`. The stored
  value is the same JSON as the Windows file (`claudeAiOauth.accessToken`,
  `expiresAt`). The builder confirms that on the Mac before relying on it.
- The project hard rule changes (owner approved approach A, 2026-11-17):
  *only ever read the login: the file on Windows, the Keychain on macOS. Never
  write, refresh or copy it.* Update `CLAUDE.md` to match.
- This Windows PC can't build or run the Mac app. Claude Code runs on the
  owner's Mac (owner, 2026-11-17), so Mac builds and compile fixes happen in a
  Claude Code session there. The owner does the hands-on Mac checks. The Mac
  needs Xcode Command Line Tools and rustup.
- The project has no git, so the folder is copied between the two computers.
  Work happens on one computer at a time, and the folder is copied over before
  switching, so the two copies never both change. The plan says at each switch
  which way to copy.
- Slint's event loop stays on the main thread, which macOS requires for the menu
  bar icon anyway.
- The theme, colors and radii in `DESIGN.md` apply on both systems.

## Approaches

- **A. One codebase, a Mac version of each Windows-only part (picked).** The
  shared code (usage, display, settings, icon drawing, Slint UI) stays as it is.
  Each Windows-only spot gets a macOS version next to it, and the build picks
  the right one. A fix or feature lands on both. Cost: the login rule above
  changes.
- **B. A separate native Mac app in Swift.** The most Mac-like result, but it
  means a second app to write and keep in step. Too much work for one Mac.
- **C. Like A, but the Mac reads a credentials file.** Keeps the file-only rule,
  but Claude Code doesn't write that file on macOS. The owner would have to
  export the login by hand every time it expires. Fragile.

## Design

### What stays the same

`usage.rs` (except where the token comes from), `display.rs`, `settings.rs`,
`icon.rs` (except the font), `ui/app.slint` (except the details below), the
poll thread, the animation, notification rules, and all current tests.

### Login (macOS)

1. Run `/usr/bin/security find-generic-password -s "Claude Code-credentials" -w`
   and parse its output with the same JSON parser and expiry check as the file.
   Then drop the text.
2. If that gives no valid token, read `~/.claude/.credentials.json` exactly as
   on Windows. (My call: Keychain first, because that's where Claude Code keeps
   the live login on a Mac. A leftover old file must not win over it.)
3. If neither gives a token, it's `NoCredentials` (or `LoginExpired` when the
   one found is expired), the same as today. The command's stdout and stderr
   are never logged or put into an error.
4. If the owner clicks Deny on the Keychain prompt (or closes it), the app stops
   running `security` until a manual Refresh or a restart. Otherwise a new prompt
   would appear every 5 minutes. (My call.)

Using Apple's `security` tool instead of linking the Keychain API means the
macOS prompt names `security`. "Always Allow" then holds across rebuilds, which
it wouldn't for an unsigned exe that changes with every build.

The token JSON parser is split out of `read_token` so the file and the Keychain
share it, and the existing tests keep covering it.

### Menu bar icon, tooltip, menu

- Same `tray-icon` code and the same 32 × 32 frames. macOS scales them to the
  menu bar height and shows the color as is (not a template image).
- Menu item "Start with Windows" is called "Start at login" on macOS.
- Left click opens the flyout, right click the menu, as today. If `tray-icon` on
  macOS can't split the clicks that way, the builder may open the menu on right
  click only and keep left click for the flyout, or say what's possible.

### Flyout (macOS)

- Opens just below the menu bar icon, right edge lined up with the icon, kept on
  the icon's screen. `flyout_position` already clamps into the work area; on the
  Mac the work area is the screen below the menu bar.
- Closes on focus loss and Esc, as today.
- The open sweep follows macOS "Reduce motion" (Accessibility → Display),
  the way it follows Windows "Animation effects" today.
- Refresh icon: Segoe Fluent Icons doesn't exist on the Mac. The button needs an
  icon that renders on both systems, and the Windows version must look the same
  as today.

### Strip → text in the menu bar (macOS)

Style C ("Strip on taskbar") is called **"Text in menu bar"** on macOS. Instead
of the strip window, the menu bar icon shows text next to it:

- current: `42% · 18%` (session · week)
- update failed, old numbers: `42% · 18% · 12m ago` (my call: the age only
  appears when the numbers are stale, to keep the menu bar short. The icon also
  goes grey, as on Windows.)
- no numbers to show: `Usage unavailable`; before the first poll: `Loading…`
- Styles A and B: no text.

The Windows strip window is never shown on macOS.

### Other Windows-only spots and their Mac versions

| Today (Windows) | macOS |
|---|---|
| Named mutex, single copy | Lock file `app.lock` in the config folder, held while running; a second copy exits |
| `tauri-winrt-notification` + AppUserModelId registry | macOS notifications, sender "Claude usage" (library is the builder's choice) |
| `auto-launch` Run key, "Start with Windows" | `auto-launch` LaunchAgent, "Start at login"; the settings switch label changes too |
| Segoe UI Bold for the icon numbers | `/System/Library/Fonts/Supplemental/Arial Bold.ttf` |
| `set_skip_taskbar`, window/taskbar icons | Not needed: the app bundle sets `LSUIElement`, so no Dock icon |
| `windows_subsystem`, `winresource` in `build.rs` | Windows only; `build.rs` skips `winresource` on macOS |
| Windows-only crates in `Cargo.toml` | Moved under `[target.'cfg(windows)'.dependencies]` |

Config folder: `dirs::config_dir()` already gives
`~/Library/Application Support/claude-usage-tray/` on macOS. Settings, crash log
and `logo.png` live there.

### Building and running on the Mac

New script `scripts/test-app.sh` (the Mac counterpart of `test-app.cmd`):

- `scripts/test-app.sh`: stops a running copy, runs `cargo build --release`, wraps
  the binary in `target/release/Claude Usage.app` (an `Info.plist` with a bundle
  id, the name "Claude usage" and `LSUIElement`), ad-hoc signs it
  (`codesign -s -`, free and local, no Apple account; my call, because macOS
  notifications need a signed bundle to show "Claude usage" as the sender), and
  opens it.
- The script is saved with LF line endings; a copy with CRLF won't run.
- `scripts/test-app.sh stop`: quits it.

The "after moving the app, untick and re-tick Start at login" rule applies on
the Mac too.

### Docs to update

- `CLAUDE.md`: the login rule, Mac commands, the app now runs on both systems.
- `DESIGN.md`: the "Text in menu bar" style for macOS, the refresh icon, and the
  macOS light/dark and Reduce motion notes.
- `docs/milestone.md`: a new milestone M5 with the steps and the owner's Mac
  checks.

### Owner's checks on the Mac

- Numbers match claude.ai Settings → Usage. The first run asks to allow
  `security` to read "Claude Code-credentials"; "Always Allow" stops it asking
  again after rebuilds.
- No Dock icon, no Cmd-Tab entry. The menu bar icon animates and goes grey when
  an update fails.
- The flyout opens under the icon, closes on clicking elsewhere and on Esc, and
  looks right in light and dark mode.
- "Text in menu bar" shows the numbers, and the age once an update fails.
- Notifications appear (allow them when macOS asks).
- Start at login survives a log out and in.
- A second launch doesn't start a second copy.
- `logo.png` in `~/Library/Application Support/claude-usage-tray/` shows.
- Windows: a run of the Windows checks from M1–M4 still passes.

## Left to the builder

- Which macOS notification crate to use, and how to read "Reduce motion".
- How to draw the refresh icon so it renders on both systems (and looks the
  same as today on Windows).
- How to split `main.rs` into shared and per-OS parts: `#[cfg]` blocks inline
  or a small per-OS module. Keep it the smallest readable change.
- Whether `cargo check --target aarch64-apple-darwin` works from Windows to
  catch Mac compile errors early. Use it if it does; it doesn't replace the
  owner's Mac run.
- The bundle id and the exact `Info.plist` contents.
