# macOS support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The tray app builds and runs on macOS (menu bar) as well as Windows 11, from one codebase.

**Architecture:** Shared code stays where it is. Every Windows-only call moves into `src/os_windows.rs`; `src/os_macos.rs` has the same functions for macOS. `main.rs` declares one module `os` and picks the file per target with `#[cfg_attr(..., path = ...)]`, so callers just write `os::notify(...)`. On macOS the login is read from the Keychain through `/usr/bin/security`, the strip becomes text next to the menu bar icon, and a bash script wraps the binary in an ad-hoc-signed `.app` with `LSUIElement`.

**Tech Stack:** Rust 2024, Slint 1.19 (winit 0.30), tray-icon 0.26, auto-launch 0.6; new for macOS only: `mac-notification-sys`, `objc2-app-kit` 0.3 (already in the dependency tree via tray-icon).

**Spec:** `docs/superpowers/specs/2026-11-17-macos-support-design.md`

## Global Constraints

- Only ever **read** the login: the file on Windows, the Keychain (service `Claude Code-credentials`) on macOS. Never write, refresh or copy it.
- The token goes only to `https://api.anthropic.com`; never printed, logged, or put in an error, fixture or test. `security`'s stdout/stderr are never logged.
- No Windows regression: the Windows app looks and behaves exactly as today. Every existing test keeps passing.
- Tasks 1–4 ran before the project had git, so they have no commit steps; each ends with the `check` skill (fmt + clippy `-D warnings` + tests).
- Code moves through git (GitHub `origin`, branch `main`): written on Windows (Tasks 1–4) and pushed, pulled on the Mac (Task 5) with its fixes pushed back, pulled on Windows (Task 6). Push before switching computers; never change both at once.
- macOS bundle id: `com.linardcreative.ClaudeUsageTray`. Display name: `Claude usage`.
- macOS labels: menu item and settings switch "Start at login"; style option "Text in menu bar".
- Menu bar text: `42% · 18%`; stale: `42% · 18% · 12m ago`; `Loading…`; `Usage unavailable`; styles A and B: no text.
- Icon numbers font on macOS: `/System/Library/Fonts/Supplemental/Arial Bold.ttf`.
- `scripts/test-app.sh` must have LF line endings.
- Theme accent `#D87756` and `DESIGN.md` radii apply on both systems.

## Review Focus

1. **Keychain prompt denied or closed** → no new prompt every 5 minutes; the app shows the no-login message and asks again only after Refresh or restart. (Task 1 `keychain_blocked` test; Task 5 owner check.)
2. **Keychain login expired, no file** → "login expired" message, not "no login". (Task 1 `best_token` test.)
3. **Old leftover `~/.claude/.credentials.json` on the Mac next to a valid Keychain login** → the Keychain login wins. (Task 1 `best_token` test.)
4. **Flyout opened from the top menu bar** → it opens below the icon, never above the screen top. (Task 1 `flyout_position` test.)
5. **App moved after "Start at login" was ticked** → the LaunchAgent points at the old path; untick and re-tick fixes it (same rule as Windows, documented in Task 4).

---

## File Structure

| File | Change |
|---|---|
| `src/usage.rs` | Split `parse_token` out of `read_token`; add `best_token`, `keychain_blocked`, `allow_keychain_prompt`, `token`; macOS `keychain_text` |
| `src/display.rs` | Add `menu_bar_text` |
| `src/main.rs` | `flyout_position` takes the icon rect; Windows code moves out; calls `os::` |
| `src/os_windows.rs` | New: every Windows-only function, moved unchanged |
| `src/os_macos.rs` | New: the same functions for macOS |
| `src/icon.rs` | Font path from `os::ICON_FONT` |
| `ui/app.slint` | Labels and refresh glyph become properties set from Rust |
| `Cargo.toml`, `build.rs` | Windows-only crates and `winresource` under `cfg(windows)`; macOS crates under `cfg(target_os = "macos")` |
| `scripts/test-app.sh` | New: build, bundle, sign, open (macOS) |
| `CLAUDE.md`, `DESIGN.md`, `docs/milestone.md`, `.claude/skills/run-app/SKILL.md` | Docs |

---

### Task 1: Shared logic with tests (Windows)

**Files:**
- Modify: `src/usage.rs`, `src/display.rs`, `src/main.rs` (`flyout_position`, `toggle_flyout`, tests)

**Interfaces:**
- Produces:
  - `usage::parse_token(text: &str, now_ms: i64) -> Result<String, UsageError>`: the JSON + expiry logic now inside `read_token`; `read_token` reads the file and calls it.
  - `usage::best_token(tries: impl IntoIterator<Item = Result<String, UsageError>>) -> Result<String, UsageError>`: first `Ok`; else `LoginExpired` if any try was `LoginExpired`; else `NoCredentials`.
  - `usage::keychain_blocked(exit_code: Option<i32>) -> bool`: `true` for any failure except exit code 44 (item not found). `#[cfg(any(target_os = "macos", test))]`.
  - `usage::allow_keychain_prompt()`: clears a `static KEYCHAIN_DENIED: AtomicBool`. Plain (all targets).
  - `usage::token(now_ms: i64) -> Result<String, UsageError>`: Windows `best_token([read_token(&credentials_path(), now_ms)])`; macOS adds the Keychain try first (Task 3). `fetch_usage` calls `token`.
  - `display::menu_bar_text(u: &Usage, stale_since: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String`.
  - `main::flyout_position(icon: [i32; 4], size: (i32, i32), gap: i32, work: [i32; 4]) -> (i32, i32)`: `icon` is `[left, top, right, bottom]`. Right edge at the icon's center as today. Above the icon (`top - gap - h`) when the icon's top is in the lower half of `work`, otherwise below (`bottom + gap`). Clamped into `work` as today.

- [ ] **Step 1: Write the failing tests**

In `src/usage.rs` tests (existing `read_token` tests stay):

```rust
#[test]
fn parse_token_reads_text() {
    assert_eq!(parse_token(CRED, 500), Ok("t".into()));
    assert_eq!(parse_token(CRED, 2000), Err(UsageError::LoginExpired));
    assert_eq!(parse_token("garbage", 0), Err(UsageError::NoCredentials));
}
#[test]
fn best_token_prefers_first_ok_then_expired() {
    use UsageError::*;
    assert_eq!(best_token([Ok("k".into()), Ok("f".into())]), Ok("k".into()));
    assert_eq!(best_token([Err(NoCredentials), Ok("f".into())]), Ok("f".into()));
    assert_eq!(best_token([Err(LoginExpired), Err(NoCredentials)]), Err(LoginExpired));
    assert_eq!(best_token([Err(NoCredentials), Err(NoCredentials)]), Err(NoCredentials));
}
#[test]
fn keychain_blocked_except_not_found() {
    assert!(!keychain_blocked(Some(0)));
    assert!(!keychain_blocked(Some(44)));
    assert!(keychain_blocked(Some(128)));
    assert!(keychain_blocked(Some(51)));
    assert!(keychain_blocked(None)); // killed by a signal
}
```

`keychain_blocked(Some(0))` is `false`: success isn't blocked.

In `src/display.rs` tests (use the existing `now()` helper and a `Usage` with session 42.0, weekly 18.0):

```rust
#[test]
fn menu_bar_text_fresh_and_stale() {
    assert_eq!(menu_bar_text(&u, None, now()), "42% · 18%");
    assert_eq!(menu_bar_text(&u, Some(now() - Duration::minutes(12)), now()), "42% · 18% · 12m ago");
}
```

In `src/main.rs` tests, replace the two flyout tests:

```rust
#[test]
fn flyout_sits_above_icon_center() {
    assert_eq!(flyout_position([1684, 1040, 1716, 1072], (280, 300), 8, WORK), (1420, 732));
}
#[test]
fn flyout_clamped_into_work_area() {
    let top_bar = [0, 48, 1920, 1080];
    assert_eq!(flyout_position([1900, 10, 1920, 40], (280, 300), 8, top_bar), (1630, 48));
    let left_bar = [48, 0, 1920, 1080];
    assert_eq!(flyout_position([8, 900, 40, 932], (280, 300), 8, left_bar), (48, 592));
}
#[test]
fn flyout_opens_below_menu_bar_icon() {
    let mac = [0, 0, 2880, 1800]; // monitor bounds, menu bar at the top
    assert_eq!(flyout_position([2500, 0, 2540, 48], (280, 300), 8, mac), (2240, 56));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test`
Expected: compile errors: `parse_token`, `best_token`, `keychain_blocked`, `menu_bar_text` not found; `flyout_position` argument type mismatch.

- [ ] **Step 3: Implement the functions in the Interfaces block**

`toggle_flyout` passes `[icon.position.x, icon.position.y, x + width, y + height]` (as `i32`) instead of `(center_x, top)`. `menu_bar_text` uses `icon_percent` and `strip_age`. `fetch_usage` calls `token(now_ms)`.

- [ ] **Step 4: Run the `check` skill**

Expected: fmt clean, clippy clean, all tests pass (37 = 32 + 5 new; the two old flyout tests were rewritten, not added).

---

### Task 2: Move Windows code into `os_windows.rs` (Windows)

**Files:**
- Create: `src/os_windows.rs`
- Modify: `src/main.rs`, `src/icon.rs`, `ui/app.slint`, `Cargo.toml`, `build.rs`

**Interfaces:**
- Consumes: Task 1 `flyout_position`.
- Produces: module `os` with this exact surface (Task 3 implements the same for macOS):

```rust
pub const AUTOSTART_LABEL: &str;   // "Start with Windows"
pub const STRIP_LABEL: &str;       // "Strip on taskbar"
pub const REFRESH_GLYPH: &str;     // "\u{E72C}"
pub const GLYPH_FONT: &str;        // "Segoe Fluent Icons"
pub const ICON_FONT: &str;         // r"C:\Windows\Fonts\segoeuib.ttf"
pub fn single_instance() -> bool;  // false: another copy runs, main returns
pub fn prepare_notifications();    // today's register_app_id
pub fn notify(title: &str, text: &str);
pub fn animations_on() -> bool;
pub fn work_area(w: &slint::Window, x: i32, y: i32) -> [i32; 4];
pub fn after_flyout_show(ww: &winit::window::Window);    // set_skip_taskbar(true)
pub fn before_settings_show(ww: &winit::window::Window); // window + taskbar icons
pub fn update_strip(s: &crate::State);
pub fn autostart(exe: &std::path::Path) -> auto_launch::AutoLaunch;
```

- [ ] **Step 1: Declare the module in `main.rs`**

```rust
#[cfg_attr(windows, path = "os_windows.rs")]
#[cfg_attr(target_os = "macos", path = "os_macos.rs")]
mod os;
```

- [ ] **Step 2: Move the code, unchanged in behavior**

Move `APP_ID`, `notify`, `register_app_id` (now `prepare_notifications`), `animations_on`, `update_strip`, `work_area`, the mutex block (now `single_instance`), the `AutoLaunchBuilder` block (now `autostart`, still quoting the path), the `set_skip_taskbar` call and the `show_settings` icon calls into `os_windows.rs`. `strip_position` and its test move into `os_windows.rs` with `update_strip`. `work_area`'s unused `w` parameter is `_w` on Windows. `main.rs` keeps `focus_window()` and `set_minimized(false)` (shared).

- [ ] **Step 3: Labels and glyph from Rust**

`ui/app.slint`: `SettingsWindow` gets `in property <string> autostart-label` and `in property <string> strip-label`; the style model becomes `["Icon + tooltip", "Icon + panel", root.strip-label]`, and the switch text becomes `root.autostart-label`. `IconButton` gets `in property <string> font`; `Flyout` gets `in property <string> refresh-glyph` and `in property <string> glyph-font`, passed to the refresh `IconButton`. `main.rs` sets them from the `os::` constants; the tray menu item uses `os::AUTOSTART_LABEL`. `icon.rs` reads `os::ICON_FONT` (`crate::os::ICON_FONT`); delete the old `shortcut:` comment.

- [ ] **Step 4: Target-specific dependencies**

`Cargo.toml`: move `tauri-winrt-notification` and `windows-sys` to `[target.'cfg(windows)'.dependencies]`, and `winresource` to `[target.'cfg(windows)'.build-dependencies]`. `build.rs`: run the `winresource` block only when `std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")`.

- [ ] **Step 5: Run the `check` skill**

Expected: same pass count as Task 1; no `windows_sys` or `winit::platform::windows` left in `main.rs` (`grep` both).

- [ ] **Step 6: Run the app (the `run-app` skill)**

Expected: tray icon, flyout, strip and settings look and behave as before. The owner checks this in Task 6 too.

---

### Task 3: macOS implementation (written on Windows)

**Files:**
- Create: `src/os_macos.rs`, `scripts/test-app.sh`
- Modify: `src/usage.rs`, `Cargo.toml`

**Interfaces:**
- Consumes: the `os` surface from Task 2, `usage::best_token`/`keychain_blocked`/`allow_keychain_prompt`, `display::menu_bar_text`.
- Produces: `os_macos.rs` with the same surface as Task 2.

- [ ] **Step 1: macOS dependencies**

`Cargo.toml` `[target.'cfg(target_os = "macos")'.dependencies]`: `mac-notification-sys` (latest; `cargo add mac-notification-sys --target 'cfg(target_os = "macos")'`), `objc2-app-kit = { version = "0.3", features = ["NSWorkspace"] }` and whatever `objc2`/`objc2-foundation` that call needs.

- [ ] **Step 2: Keychain read in `usage.rs`**

`#[cfg(target_os = "macos")] fn keychain_text() -> Option<String>`: returns `None` at once if `KEYCHAIN_DENIED` is set. Runs `/usr/bin/security find-generic-password -s "Claude Code-credentials" -w` with `std::process::Command::output()`. Success: `Some(stdout trimmed)`. Failure: if `keychain_blocked(status.code())`, set `KEYCHAIN_DENIED`; return `None`. Never format stdout/stderr into anything. `token` on macOS: `best_token([keychain_text().map_or(Err(NoCredentials), |t| parse_token(&t, now_ms)), read_token(&credentials_path(), now_ms)])`. In `main.rs`'s poll loop, call `usage::allow_keychain_prompt()` when a manual Refresh woke the loop (`Ok(())` branch).

- [ ] **Step 3: `os_macos.rs`**

- Constants: "Start at login", "Text in menu bar", `"↻"`, `""` (default font), `/System/Library/Fonts/Supplemental/Arial Bold.ttf`.
- `single_instance`: create `settings::config_dir()`, open/create `app.lock` in it, `File::try_lock()`; keep the `File` in a `static OnceLock<File>` so the lock lasts until exit.
- `prepare_notifications`: `mac_notification_sys::set_application("com.linardcreative.ClaudeUsageTray")`, error ignored. `notify`: `send_notification(title, None, text, None)`, error ignored.
- `animations_on`: `!NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()`.
- `work_area`: bounds `[x, y, x + w, y + h]` of the monitor from `w.with_winit_window(|ww| ww.available_monitors())` that contains `(x, y)`, else the first; physical pixels.
- `after_flyout_show`, `before_settings_show`: empty (the bundle's `LSUIElement` keeps it out of the Dock).
- `update_strip`: never shows the `Strip` window (hide it if visible). Text: `""` unless style is `Strip`; else `menu_bar_text(u, s.error.map(|_| at), now)` when `crate::shows_numbers(s.error)` and there is data, `"Loading…"` with no data and no error, else `"Usage unavailable"`. Set it with `tray.set_title(...)` (empty → `None`) through `crate::APP` (skip if `APP` isn't set yet), and only when it changed since the last call (a `thread_local!` `RefCell<String>`).
- `autostart`: `AutoLaunchBuilder` with `set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)`, the exe path **unquoted**.

- [ ] **Step 4: `scripts/test-app.sh`** (LF line endings, `#!/bin/bash`, `set -e`)

- `stop` argument: `pkill -x claude-usage-tray || true`, echo "Stopped.", exit.
- Else: `cd` to the project root, `pkill -x claude-usage-tray || true`, `cargo build --release`, recreate `target/release/Claude Usage.app/Contents/{MacOS,Info.plist}`, copy the binary into `MacOS/`, `codesign --force -s - "target/release/Claude Usage.app"`, `open` it, echo where to look (menu bar, top right) and what to check (`docs/milestone.md`, M5).
- `Info.plist` keys: `CFBundleIdentifier` = bundle id, `CFBundleName`/`CFBundleDisplayName` = `Claude usage`, `CFBundleExecutable` = `claude-usage-tray`, `CFBundlePackageType` = `APPL`, `CFBundleShortVersionString` = Cargo version, `LSUIElement` = `true`.

- [ ] **Step 5: Try a macOS compile check from Windows**

Run: `cargo check --target aarch64-apple-darwin`
Expected: compiles. If it fails only inside a dependency's build script (C code needing the macOS SDK), note it and move on: Task 5 builds on the Mac. Errors in our own files get fixed now.

- [ ] **Step 6: Run the `check` skill** (Windows still clean).

---

### Task 4: Docs (Windows)

**Files:** `CLAUDE.md`, `DESIGN.md`, `docs/milestone.md`, `.claude/skills/run-app/SKILL.md`

- [ ] **Step 1:** `CLAUDE.md`: it's a Windows 11 + macOS app. Login hard rule as in Global Constraints. Mac commands: `scripts/test-app.sh`, `scripts/test-app.sh stop`. The "after moving the app" rule covers "Start at login" too.
- [ ] **Step 2:** `DESIGN.md`: macOS section: "Text in menu bar" (formats from Global Constraints), refresh glyph `↻` in the system font on macOS, light/dark follows macOS, the sweep follows "Reduce motion".
- [ ] **Step 3:** `docs/milestone.md`: add "M5 — macOS support — `processing`" with Tasks 1–6 as steps and the owner's Mac checks from the spec, plus "Windows checks M1–M4 still pass".
- [ ] **Step 4:** `run-app` skill: add the macOS way (`scripts/test-app.sh`; look top right in the menu bar).

---

### Task 5: Build and check on the Mac (Claude Code on the owner's Mac)

Before: the owner pushes from Windows, then on the Mac runs `git clone https://github.com/linard-creative/claude-usage-taskbar.git` (or `git pull` in an existing clone). Needs Xcode Command Line Tools (`xcode-select --install`) and rustup.

**Watch for on the first Mac run:**

- Tray icon missing or odd over full-screen apps: tray-icon wants the icon created after the event loop starts on macOS (`src/main.rs` builds it before). Fix if seen: on macOS only, wrap the setup from `TrayIconBuilder` onward in `slint::Timer::single_shot(Duration::ZERO, …)`.
- The UI stutters for up to 2 s when a notification is sent (mac-notification-sys waits on the main thread). Fix if seen: send from `std::thread::spawn` in `os_macos::notify`.
- Flyout doesn't close on clicking elsewhere / Esc (focus on macOS 14+ isn't confirmed).

- [ ] **Step 1: Confirm the Keychain shape without printing the token**

Run: `security find-generic-password -s "Claude Code-credentials" -w | python3 -c 'import json,sys; d=json.load(sys.stdin)["claudeAiOauth"]; print(sorted(d))'`
Expected: a key list including `accessToken` and `expiresAt`. If the shape differs, update `parse_token` and its test.

- [ ] **Step 2: `scripts/test-app.sh`** (git keeps it executable)

Expected: builds, the app opens in the menu bar, no Dock icon. Fix compile errors in `os_macos.rs`/`usage.rs` only; never touch the Windows code paths here.

- [ ] **Step 3: `cargo clippy --all-targets -- -D warnings && cargo test`** on the Mac. Expected: clean, all pass.

- [ ] **Step 4: Owner's Mac checks** (the list in the spec, plus: click Deny on the first Keychain prompt → no new prompt within 10 minutes; Refresh → it asks again).

- [ ] **Step 5:** Commit the Mac fixes and push them, when the owner asks.

---

### Task 6: Back on Windows

- [ ] **Step 0: `git pull`** to get the Mac fixes.
- [ ] **Step 1: Run the `check` skill.** Expected: clean, all pass.
- [ ] **Step 2: `scripts\test-app.cmd`**, then the owner runs the Windows checks from M1–M4 (flyout, strip, notifications, Start with Windows, light/dark).
- [ ] **Step 3:** Mark M5 `completed` in `docs/milestone.md`.
