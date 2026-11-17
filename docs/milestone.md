# Milestones

Status: `pending` | `processing` | `completed`

Design: [specs/2026-11-17-claude-usage-tray-design.md](superpowers/specs/2026-11-17-claude-usage-tray-design.md)
Plan (M1): [plans/2026-11-17-claude-usage-tray.md](superpowers/plans/2026-11-17-claude-usage-tray.md)

Each task is built by a helper agent and checked by a reviewer. Steps of a
running task show `processing` together and are updated when the task finishes.

## M1 — Tray icon + flyout (style B) — `completed`

### Task 1 — Usage data — `completed`
- [x] Save a real usage response as test data — `completed`
- [x] Write failing tests — `completed`
- [x] Read Claude Code login, call the endpoint, parse the response — `completed`
- [x] Tests pass (6/6) — `completed`
- [x] Live check against the real endpoint — `completed`
- [x] Format, lint, tests clean — `completed`
- [x] Task review — `completed`

### Task 2 — Display text and warning level — `completed`
- [x] Write failing tests — `completed`
- [x] Warning level, icon percent, reset text, tooltip, "updated" text, error messages — `completed`
- [x] Tests pass (8/8) — `completed`
- [x] Format, lint, tests clean — `completed`
- [x] Task review — `completed`

### Task 3 — Settings file — `completed`
- [x] Write failing tests — `completed`
- [x] Load/save `settings.toml`, defaults, clamp hold time — `completed`
- [x] Tests pass (5/5) — `completed`
- [x] Format, lint, tests clean — `completed`
- [x] Task review — `completed`

### Task 4 — Icon frames and animation — `completed`
- [x] Write failing tests — `completed`
- [x] Draw number, logo and error icons; build fade/switch/off cycle — `completed`
- [x] Tests pass (5/5) — `completed`
- [x] Save icon previews as PNGs — `completed`
- [x] Format, lint, tests clean — `completed`
- [x] Task review — `completed`

### Task 5 — Tray app — `completed`
- [x] Single copy only — `completed`
- [x] Background polling every 5 min (15 min after rate limit) — `completed`
- [x] Apply results: tooltip, icon, error states — `completed`
- [x] Number ↔ logo animation — `completed`
- [x] Right-click menu: Refresh, Quit (Settings… and Start with Windows wired in Task 7) — `completed`
- [x] Event loop, no console window in release — `completed`
- [x] Builds and launches — `completed`
- [x] Format, lint, tests clean — `completed`
- [x] Task review (1 fix: grey icon while rate-limited) — `completed`

### Task 6 — Flyout panel — `completed`
- [x] Flyout layout (two bars, reset times, updated, refresh) — `completed`
- [x] Opens above the tray icon on left click — `completed`
- [x] Closes on focus loss / Esc, hidden from taskbar — `completed`
- [x] Refresh button — `completed`
- [x] Builds and launches — `completed`
- [x] Format, lint, tests clean (26/26) — `completed`
- [x] Task review — `completed`

### Task 7 — Settings window and Start with Windows — `completed`
- [x] Settings window (animation, hold time, About Slint) — `completed`
- [x] Save settings and apply immediately — `completed`
- [x] Start with Windows menu toggle — `completed`
- [x] Load your logo from the config folder — `completed`
- [x] Builds and launches — `completed`
- [x] Format, lint, tests clean; release build has no console — `completed`
- [x] Task review — `completed`

### Final — `completed`
- [x] Whole-project review (ready with 1 fix) — `completed`
- [x] Fixes from the review: refresh after sleep, crash log, shared stale rule (27/27 tests) — `completed`

### Your checks (owner) — `completed`
- [x] Numbers match claude.ai Settings → Usage — `completed`
- [x] Tray icon looks right at your display scaling — `completed`
- [x] Flyout looks right in light and dark mode — `completed`
- [x] Clicking the icon opens/closes the flyout cleanly; no taskbar button flashes — `completed`
- [x] Error state: rename the credentials file, Refresh, rename back — `completed`
- [x] Start with Windows survives sign-out/in — `completed`
- [x] Your logo shows after dropping `logo.png` in `%APPDATA%\claude-usage-tray\` — `completed`
- [x] Settings window looks right; changes apply at once and survive a restart — `completed`
- [x] After waking the laptop from sleep, numbers refresh within ~30 s — `completed`
- [x] After 5+ hours idle, the app still shows numbers (not "Usage format changed") — `completed`
- [x] Memory use in Task Manager stays small after a day — `completed`

## M2 — Selectable display style — `completed`
- [x] Style A: tray icon + tooltip only — `completed`
- [x] Style B: tray icon + flyout (done in M1) — `completed`
- [x] Style C: always-visible strip over the taskbar — `completed`
- [x] Style picker in settings — `completed`
- [x] Format, lint, tests clean (29/29) — `completed`
- [x] Fix: strip survives Win+D and comes back when Windows hides it (32/32 tests) — `completed`

### Your checks (owner) — `completed`
- [x] Settings → Display switches between the three styles at once and survives a restart — `completed`
- [x] Icon + tooltip: left click does nothing, hover still shows both limits — `completed`
- [x] Strip sits left of the tray icons and doesn't cover anything you use — `completed`
- [x] Strip stays visible after clicking the taskbar or Start — `completed`
- [x] Strip hides during a full-screen video or game and comes back after — `completed`
- [x] Strip looks right in light and dark mode — `completed`

## M3 — Notifications — `completed`
- [x] Notify near a limit (threshold setting) — `completed`
- [x] Notify when a limit resets — `completed`
- [x] Format, lint, tests clean (31/31) — `completed`
- [x] Fix: warn at start when already above "Notify at"; switch from tray balloons (dropped by Windows under Do Not Disturb) to modern notifications, sender "Claude usage" (32/32 tests) — `completed`

### Your checks (owner) — `completed`
- [x] A notification appears when a limit crosses "Notify at", or at app start when already above it (with Do Not Disturb on, it goes quietly to the notification center: click the bell by the clock) — `completed`
- [x] A notification appears when a limit you'd pushed past "Notify at" resets — `completed`
- [x] Turning each switch off stops that notification — `completed`
- [x] Notify settings survive a restart — `completed`

## M4 — Pixel matrix design — `completed`

Design: [DESIGN.md](../DESIGN.md) · Mock: [design-mock.html](design-mock.html)

- [x] Owner picks the strip: pixel bars (A) — `completed`
- [x] Check a transparent, rounded (20px) frameless window works in Slint — `completed`
- [x] Flyout: matrix bars, dot-matrix numerals, new colors and radii — `completed`
- [x] Flyout: grey cells when an update fails — `completed`
- [x] Flyout: open sweep (skipped when Windows animations are off) — `completed`
- [x] Strip: two-row pixel bars, 40px tall — `completed`
- [x] Format, lint, tests clean (32/32) — `completed`

### Your checks (owner) — `completed`
- [x] Flyout and strip match the mock in light and dark mode — `completed`
- [x] Bars and numbers stay sharp at your display scaling — `completed`
- [x] Rename the credentials file, Refresh: cells go grey; rename back — `completed`

## M5 — macOS support — `completed`

Design: [specs/2026-11-17-macos-support-design.md](superpowers/specs/2026-11-17-macos-support-design.md)

- [x] Task 1 — Shared logic and tests (37/37) — `completed`
- [x] Task 2 — Windows code moved to `os_windows.rs` — `completed`
- [x] Task 3 — macOS code and `scripts/test-app.sh` — `completed`
- [x] Task 4 — Docs — `completed`
- [x] Task 5 — Build and check on the Mac (36/36) — `completed`
- [x] Task 6 — Back on Windows: check (37/37) + Windows checks — `completed`

### Your checks (owner) on the Mac — `completed`
- [x] Numbers match claude.ai Settings → Usage. The first run asks to allow `security` to read "Claude Code-credentials"; "Always Allow" stops it asking again after rebuilds — `completed`
- [x] Deny check: click Deny on the first Keychain prompt; no new prompt within 10 minutes; Refresh asks again — `completed`
- [x] No Dock icon, no Cmd-Tab entry. The menu bar icon animates and goes grey when an update fails — `completed`
- [x] The flyout opens under the icon, closes on clicking elsewhere and on Esc, and looks right in light and dark mode — `completed`
- [x] "Text in menu bar" shows the numbers, and the age once an update fails — `completed`
- [x] Notifications appear (allow them when macOS asks) — `completed`
- [x] Start at login survives a log out and in — `completed`
- [x] A second copy doesn't start: run `open -n "target/release/Claude Usage.app"` (plain `open` only brings the running copy forward) and confirm only one menu bar icon remains — `completed`
- [x] `logo.png` in `~/Library/Application Support/claude-usage-tray/` shows — `completed`

### Your checks (owner) on Windows — `completed`
- [x] M1–M4 checks still pass — `completed`

## M6 — Settings window redesign — `completed`

Design: [DESIGN.md](../DESIGN.md) "Settings" · Mock: [design-mock.html](design-mock.html)

- [x] Owner approves the mock — `completed`
- [x] Settings window in the pixel matrix look: groups, pick-one buttons, LED switches, −/+ hold time, "Notify at" cell bar — `completed`
- [x] Format, lint, tests clean (38/38) — `completed`
- [x] Fix: controls needed two clicks (the focus layer ate the first); "Notify at" bar had no click area — `completed`

### Your checks (owner) — `completed`
- [x] Settings looks like the mock in light and dark mode — `completed`
- [x] Every control still changes the app at once and survives a restart — `completed`
- [x] "Notify at": click, drag and arrow keys move it between 50% and 99%; it goes grey when "Near a limit" is off — `completed`
- [x] Tab moves through every control, with an orange focus ring — `completed`
- [x] On the Mac: same checks (labels say "Text in menu bar" and "Start at login") — `completed`

## M7 — Model limits in the flyout — `completed`

Design: [specs/2026-11-18-model-limits-design.md](superpowers/specs/2026-11-18-model-limits-design.md)

- [x] Owner approves the design — `completed`
- [x] Plan written: [plans/2026-11-18-model-limits.md](superpowers/plans/2026-11-18-model-limits.md) — `completed`
- [x] Task 1 — Parse model limits — `completed`
- [x] Task 2 — Tooltip lines — `completed`
- [x] Task 3 — Model rows in the flyout — `completed`

### Your checks (owner) — `completed`
- [x] Flyout shows a "Weekly, <model>" bar per model, matching claude.ai Settings → Usage — `completed`
- [x] Tooltip shows a line per model — `completed`
- [x] Icon color and notifications still follow only session and weekly — `completed`
- [x] Turn off Wi-Fi, press Refresh: all bars, model bars too, go grey; turn Wi-Fi back on — `completed`
- [x] The flyout with model rows sits fully above the taskbar (below the menu bar on the Mac) — `completed`
