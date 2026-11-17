---
name: run-app
description: Build and launch the tray app so the owner can see a change in their tray. Use when asked to run, start, or try the app.
---

1. Stop any running copy (only one copy may run):
   `Get-Process claude-usage-tray -ErrorAction SilentlyContinue | Stop-Process -Force`
2. Build: `cargo build` (add `--release` if the owner asks for the release build).
   On a build error, report it in plain words and stop.
3. Launch it detached so it keeps running after the command:
   `Start-Process -WindowStyle Hidden target\debug\claude-usage-tray.exe`
   (or `target\release\...` for a release build, which has no console).
   The debug build is a console app: without `-WindowStyle Hidden` it opens a
   console window, and closing that window kills the app. When running from an
   agent shell, `Start-Process -NoNewWindow` also works.
4. Tell the owner where to look: the tray area near the clock. On Windows 11
   new tray icons may be hidden behind the `^` overflow arrow; they can drag
   it onto the taskbar or enable it under Settings > Personalization >
   Taskbar > Other system tray icons.

To stop it: right-click the tray icon > Quit, or repeat step 1.

## On macOS

- Stop: `scripts/test-app.sh stop`
- Build and launch (release, as "Claude Usage.app", signed ad-hoc):
  `scripts/test-app.sh` (first time: `chmod +x scripts/test-app.sh`)
- Tell the owner where to look: top right in the menu bar. There is no Dock icon.
