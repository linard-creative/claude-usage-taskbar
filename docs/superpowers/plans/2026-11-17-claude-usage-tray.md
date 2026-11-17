# Claude Usage Tray (Milestone 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Windows 11 tray app that shows Claude Pro plan usage as an animated tray icon (number ↔ logo), a tooltip, and a click-to-open flyout, with animation settings.

**Architecture:** Pure logic (parsing, display text, settings, icon pixels) lives in small modules with unit tests. `main.rs` wires it to `tray-icon` and Slint windows: a background thread polls the endpoint and hands results to the Slint event loop with `slint::invoke_from_event_loop`; a single-shot `slint::Timer` walks the icon animation cycle.

**Tech Stack:** Rust 2024 (stable 1.99, MSVC), `slint` + `slint-build`, `tray-icon`, `ureq`, `serde`/`serde_json`/`toml`, `chrono`, `dirs`, `tiny-skia`, `ab_glyph`, `auto-launch`, `windows-sys`.

**Spec:** `docs/superpowers/specs/2026-11-17-claude-usage-tray-design.md`

## Global Constraints

- No git: skip all commit steps; instead each task ends with the `check` skill passing.
- Invoke `ponytail:ponytail` before writing code in every task.
- Credentials: only read `%USERPROFILE%\.claude\.credentials.json`; fields `claudeAiOauth.accessToken`, `claudeAiOauth.expiresAt` (Unix ms). Never write it.
- Token goes only to `GET https://api.anthropic.com/api/oauth/usage` with headers `Authorization: Bearer <token>` and `anthropic-beta: oauth-2025-04-20`. Never in logs, errors, fixtures, or tests.
- Poll every 5 minutes, on startup, and on refresh; after HTTP 429 wait 15 minutes.
- Level thresholds use the higher of session/weekly: `< 70` normal, `70–89` warn, `>= 90` high.
- Icon number = session percent rounded, clamped to 0–100; `100` drawn in a smaller font.
- Animation: `fade` (default) | `switch` | `off`; hold 3 s default, clamped 1–30 s; fade = 8 frames over ~300 ms.
- Config folder `%APPDATA%\claude-usage-tray\` with `settings.toml` and optional `logo.png`.
- Error copy, verbatim from the spec:
  - NoCredentials: `Sign in to Claude Code to see usage`
  - LoginExpired: `Open Claude Code to refresh your login`
  - Network with earlier data: `Couldn't update — last updated {N} min ago`
  - Network without data: `Couldn't reach Anthropic. Retrying in 5 min`
  - RateLimited: `Rate limited — retrying in 15 min`
  - BadFormat: `Usage format changed — app needs an update`
- Only `five_hour` and `seven_day` are read; other fields ignored.
- Release build has no console window: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`.

## Review Focus

1. Token expires while the app runs (Claude Code not opened for a day): show `!` + login message, then recover on its own once Claude Code refreshes the file. → Task 1 tests `expired_token_is_login_expired` / `fresh_token_is_ok`.
2. Credentials file present but a different shape (no `claudeAiOauth`, not JSON): `NoCredentials`, never a panic. → Task 1 test `odd_credentials_are_no_credentials`.
3. Utilization fractional or above 100 (`41.6`, `100.4`): icon shows `42` / `100`. → Task 2 test `percent_rounds_and_clamps`.
4. `resets_at` already in the past (limit reset, next poll not yet run): text `resetting now`, not a negative duration. → Task 2 test `past_reset_says_resetting_now`.
5. Hand-edited `settings.toml` (`hold_seconds = 0`, `animation = "spin"`, garbage): clamp or fall back to defaults, never crash. → Task 3 tests.

---

### Task 1: Usage data (credentials, endpoint, parsing)

**Files:**
- Modify: `Cargo.toml` (add `ureq`, `serde` with `derive`, `serde_json`, `chrono` with `serde`)
- Create: `src/usage.rs` (with `#[cfg(test)] mod tests`)
- Create: `tests/fixtures/usage.json` (by the `usage-fixture` skill)
- Modify: `src/main.rs` (`mod usage;`)

**Interfaces:**
- Produces:
  - `pub struct Limit { pub percent: f64, pub resets_at: Option<chrono::DateTime<Utc>> }`
  - `pub struct Usage { pub session: Limit, pub weekly: Limit }` (both `Clone, Debug, PartialEq`)
  - `pub enum UsageError { NoCredentials, LoginExpired, RateLimited, Network, BadFormat }` (`Clone, Copy, Debug, PartialEq`)
  - `pub fn parse_usage(json: &str) -> Result<Usage, UsageError>`
  - `pub fn read_token(path: &Path, now_ms: i64) -> Result<String, UsageError>`
  - `pub fn credentials_path() -> PathBuf`
  - `pub fn fetch_usage() -> Result<Usage, UsageError>`

- [ ] **Step 1: Save a real response.** Run the `usage-fixture` skill. Expected: `tests/fixtures/usage.json` exists. If its field names differ from `five_hour`/`seven_day`/`utilization`/`resets_at`, use the real names everywhere below and tell the owner.

- [ ] **Step 2: Write the failing tests** in `src/usage.rs`:

```rust
#[test]
fn parses_real_fixture() {
    let u = parse_usage(include_str!("../tests/fixtures/usage.json")).unwrap();
    assert!((0.0..=100.0).contains(&u.session.percent));
    assert!((0.0..=100.0).contains(&u.weekly.percent));
}

#[test]
fn parses_values_and_ignores_extra_fields() {
    let u = parse_usage(r#"{"five_hour":{"utilization":42.0,"resets_at":"2026-11-17T16:00:00+00:00"},
        "seven_day":{"utilization":18.5,"resets_at":null},"seven_day_opus":null,"x":1}"#).unwrap();
    assert_eq!(u.session.percent, 42.0);
    assert_eq!(u.session.resets_at.unwrap().to_rfc3339(), "2026-11-17T16:00:00+00:00");
    assert_eq!(u.weekly.percent, 18.5);
    assert_eq!(u.weekly.resets_at, None);
}

#[test]
fn missing_limit_is_bad_format() {
    assert_eq!(parse_usage(r#"{"five_hour":{"utilization":1}}"#), Err(UsageError::BadFormat));
    assert_eq!(parse_usage("not json"), Err(UsageError::BadFormat));
}

#[test]
fn expired_token_is_login_expired() { /* temp file {"claudeAiOauth":{"accessToken":"t","expiresAt":1000}}, now_ms 2000 → Err(LoginExpired) */ }

#[test]
fn fresh_token_is_ok() { /* same file, now_ms 500 → Ok("t") */ }

#[test]
fn odd_credentials_are_no_credentials() { /* missing file, "{}", "garbage" → Err(NoCredentials) each */ }
```

Write temp files under `std::env::temp_dir()` with a unique name per test.

- [ ] **Step 3: Run tests to verify they fail.** Run: `cargo test usage::` — Expected: compile errors (functions not defined).

- [ ] **Step 4: Implement** the Interfaces in `src/usage.rs`.
  - `parse_usage`: serde structs for the two limits only (serde ignores unknown fields by default); `resets_at: Option<DateTime<Utc>>`. Any serde error → `BadFormat`.
  - `read_token`: unreadable/invalid/missing field → `NoCredentials`; `expiresAt <= now_ms` → `LoginExpired`.
  - `credentials_path`: `dirs::home_dir()/.claude/.credentials.json` (add `dirs`).
  - `fetch_usage`: `read_token(credentials_path(), Utc::now().timestamp_millis())`, then `ureq` GET with the two headers and a 15 s timeout. Status 401 → `LoginExpired`, 429 → `RateLimited`, other non-2xx or transport error → `Network`, body → `parse_usage`.

- [ ] **Step 5: Run tests.** Run: `cargo test usage::` — Expected: 6 passed.

- [ ] **Step 6: Live smoke check.** Add a temporary `println!("{:?}", usage::fetch_usage())` in `main`, `cargo run`, confirm it prints `Ok(Usage { .. })` with numbers matching claude.ai Settings → Usage, then remove the line.

- [ ] **Step 7:** Run the `check` skill. Expected: fmt, clippy, tests all clean.

---

### Task 2: Display text and level

**Files:**
- Create: `src/display.rs` (with tests)
- Modify: `src/main.rs` (`mod display;`)

**Interfaces:**
- Consumes: `Usage`, `Limit`, `UsageError` from Task 1.
- Produces:
  - `pub enum Level { Normal, Warn, High }` (`Clone, Copy, Debug, PartialEq`)
  - `pub fn level(u: &Usage) -> Level`
  - `pub fn icon_percent(p: f64) -> u8` (rounded, clamped 0–100)
  - `pub fn reset_text<Tz: TimeZone>(at: Option<DateTime<Utc>>, now: DateTime<Utc>, tz: &Tz) -> String where Tz::Offset: Display`
  - `pub fn tooltip<Tz: TimeZone>(u: &Usage, now: DateTime<Utc>, tz: &Tz) -> String where Tz::Offset: Display`
  - `pub fn updated_text(at: DateTime<Utc>, now: DateTime<Utc>) -> String`
  - `pub fn error_text(e: UsageError, has_data: bool, minutes_since: i64) -> String`

- [ ] **Step 1: Write the failing tests:**

```rust
#[test] fn level_uses_higher_limit() {
    assert_eq!(level(&u(10.0, 69.9)), Level::Normal);
    assert_eq!(level(&u(10.0, 70.0)), Level::Warn);
    assert_eq!(level(&u(89.9, 0.0)), Level::Warn);
    assert_eq!(level(&u(5.0, 90.0)), Level::High);
}
#[test] fn percent_rounds_and_clamps() {
    assert_eq!(icon_percent(41.6), 42); assert_eq!(icon_percent(100.4), 100); assert_eq!(icon_percent(-3.0), 0);
}
#[test] fn reset_text_relative_under_24h() { /* now + 2h13m → "in 2h 13m"; now + 45m → "in 45m" */ }
#[test] fn reset_text_weekday_after_24h() { /* now 2026-11-17 (Tue) 12:00Z, at 2026-11-23T09:00Z, tz Utc → "Mon 09:00" */ }
#[test] fn past_reset_says_resetting_now() { /* at = now - 1m → "resetting now"; None → "reset time unknown" */ }
#[test] fn tooltip_two_lines() {
    /* session 42 in 2h13m, weekly 18 Mon 09:00 →
       "Session 42% · resets in 2h 13m\nWeekly 18% · resets Mon 09:00" */
}
#[test] fn updated_text_minutes() { /* 20 s → "Updated just now"; 61 s → "Updated 1 min ago"; 12 min → "Updated 12 min ago" */ }
#[test] fn error_text_matches_spec() { /* one assert per Global Constraints copy line; Network with data and 12 → "Couldn't update — last updated 12 min ago" */ }
```

`u(s, w)` is a test helper building `Usage` with `resets_at: None`.

- [ ] **Step 2: Run to verify they fail.** Run: `cargo test display::` — Expected: compile errors.

- [ ] **Step 3: Implement** the Interfaces. Under 24 h → `in {h}h {m}m` (omit `0h`); otherwise `at.with_timezone(tz).format("%a %H:%M")`.

- [ ] **Step 4: Run tests.** Run: `cargo test display::` — Expected: 8 passed.

- [ ] **Step 5:** Run the `check` skill.

---

### Task 3: Settings

**Files:**
- Create: `src/settings.rs` (with tests)
- Modify: `Cargo.toml` (add `toml`), `src/main.rs` (`mod settings;`)

**Interfaces:**
- Produces:
  - `#[serde(rename_all = "lowercase")] pub enum Animation { Fade, Switch, Off }`
  - `pub struct Settings { pub animation: Animation, pub hold_seconds: u32 }`, `Default` = `Fade`, `3`; `#[serde(default)]`
  - `pub fn parse_settings(text: &str) -> Settings` (bad TOML → default; `hold_seconds` clamped 1–30)
  - `pub fn config_dir() -> PathBuf` (`dirs::config_dir()/claude-usage-tray`)
  - `pub fn load() -> Settings` (missing file → default)
  - `pub fn save(s: &Settings) -> std::io::Result<()>` (creates the folder)

- [ ] **Step 1: Write the failing tests:**

```rust
#[test] fn defaults() { assert_eq!(parse_settings(""), Settings { animation: Animation::Fade, hold_seconds: 3 }); }
#[test] fn reads_values() { assert_eq!(parse_settings("animation = \"off\"\nhold_seconds = 10"), Settings { animation: Animation::Off, hold_seconds: 10 }); }
#[test] fn clamps_hold() { assert_eq!(parse_settings("hold_seconds = 0").hold_seconds, 1); assert_eq!(parse_settings("hold_seconds = 99").hold_seconds, 30); }
#[test] fn bad_input_gives_defaults() { assert_eq!(parse_settings("animation = \"spin\""), Settings::default()); assert_eq!(parse_settings("{{garbage"), Settings::default()); }
#[test] fn round_trips() { /* toml::to_string(&s) then parse_settings → equal */ }
```

- [ ] **Step 2: Run to verify they fail.** Run: `cargo test settings::` — Expected: compile errors.
- [ ] **Step 3: Implement** the Interfaces.
- [ ] **Step 4: Run tests.** Run: `cargo test settings::` — Expected: 5 passed.
- [ ] **Step 5:** Run the `check` skill.

---

### Task 4: Icon frames and animation cycle

**Files:**
- Create: `src/icon.rs` (with tests)
- Modify: `Cargo.toml` (add `tiny-skia`, `ab_glyph`), `src/main.rs` (`mod icon;`)

**Interfaces:**
- Consumes: `Level` (Task 2), `Animation`, `Settings` (Task 3).
- Produces:
  - `pub const SIZE: u32 = 32;` — every frame is `SIZE*SIZE*4` RGBA bytes
  - `pub fn number_frame(percent: u8, level: Level, stale: bool) -> Vec<u8>`
  - `pub fn error_frame() -> Vec<u8>` (`!` in a red disc)
  - `pub fn logo_frame(logo_png: Option<&Path>) -> Vec<u8>` (missing/unreadable → drawn neutral asterisk)
  - `pub fn cycle(number: &[u8], logo: &[u8], s: &Settings) -> Vec<(Vec<u8>, Duration)>`

- [ ] **Step 1: Write the failing tests:**

```rust
#[test] fn frames_have_icon_size() {
    let n = SIZE as usize * SIZE as usize * 4;
    assert_eq!(number_frame(42, Level::Normal, false).len(), n);
    assert_eq!(number_frame(100, Level::High, false).len(), n);
    assert_eq!(error_frame().len(), n);
    assert_eq!(logo_frame(None).len(), n);
}
#[test] fn level_changes_pixels() { assert_ne!(number_frame(42, Level::Normal, false), number_frame(42, Level::High, false)); }
#[test] fn cycle_off_is_number_only() { /* len 1, frame == number, duration 3 s */ }
#[test] fn cycle_switch_alternates() { /* hold 5 → [(number,5s),(logo,5s)] */ }
#[test] fn cycle_fade_has_8_blend_frames_each_way() {
    /* len 18: number(3s), 8 blends ~37ms each, logo(3s), 8 blends back;
       blend frame 4 differs from both number and logo */
}
```

- [ ] **Step 2: Run to verify they fail.** Run: `cargo test icon::` — Expected: compile errors.

- [ ] **Step 3: Implement** the Interfaces.
  - Disc fill colors (white text on all): Normal `#4A4A4A`, Warn `#C77700`, High `#C42B1C`, stale `#8A8A8A`.
  - Font: load `C:\Windows\Fonts\segoeuib.ttf` once (`std::sync::OnceLock`), `// shortcut: uses the system Segoe UI Bold, bundle a font if this ever runs off Windows`.
  - Logo: `tiny_skia::Pixmap::load_png`, scaled to `SIZE` with `draw_pixmap` + transform.
  - Blend: per-byte linear mix `a*(1-t) + b*t`, `t = i/9` for `i in 1..=8`; total fade ≈ 300 ms.
  - tiny-skia pixmaps are premultiplied; convert to straight RGBA before returning (`tray-icon` expects straight).

- [ ] **Step 4: Run tests.** Run: `cargo test icon::` — Expected: 5 passed.
- [ ] **Step 5: Eyeball it.** Temporary test that writes `number_frame(42,…)`, `number_frame(100,…)`, `error_frame()`, `logo_frame(None)` as PNGs to `std::env::temp_dir()`; show them to the owner; delete the test.
- [ ] **Step 6:** Run the `check` skill.

---

### Task 5: Tray app — polling, animated icon, tooltip, menu

**Files:**
- Modify: `Cargo.toml` (add `slint`, `tray-icon`, `windows-sys` with `Win32_Foundation`, `Win32_System_Threading`; `slint-build` in `[build-dependencies]`)
- Create: `build.rs`, `ui/app.slint` (empty `export component Flyout inherits Window {}` placeholder for now)
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: everything from Tasks 1–4.
- Produces (in `main.rs`, used by Tasks 6–7):
  - `struct State { last: Option<(Usage, DateTime<Utc>)>, error: Option<UsageError>, settings: Settings }` held in `Rc<RefCell<State>>`
  - `fn apply_result(state, tray, result: Result<Usage, UsageError>)` — updates state, tooltip, rebuilds the icon cycle
  - `fn restart_animation(state, tray)` — rebuilds `cycle(...)` and restarts the timer
  - a `std::sync::mpsc::Sender<()>` named `refresh_tx`; sending `()` triggers an immediate poll

- [ ] **Step 1: Single instance.** `CreateMutexW` named `Local\claude-usage-tray`; if `GetLastError() == ERROR_ALREADY_EXISTS`, exit quietly.
- [ ] **Step 2: Poll thread.** Loop: `fetch_usage()`, post result via `slint::invoke_from_event_loop` to `apply_result`, then `refresh_rx.recv_timeout(5 min, or 15 min after RateLimited)`.
- [ ] **Step 3: `apply_result`.** Rules from the spec's error table: Ok → store with `Utc::now()`; `Network` with data → keep data, mark stale; `RateLimited` → keep icon; others → error icon. Tooltip = `display::tooltip` or `display::error_text`.
- [ ] **Step 4: Animation.** One `slint::Timer` in single-shot mode stepping through `cycle(...)`: `tray.set_icon(Icon::from_rgba(frame, SIZE, SIZE))`, then schedule the next step after its duration. Error state: show `error_frame()` only. Build `tray_icon::Icon`s once per cycle, not per tick.
- [ ] **Step 5: Menu.** `muda` (re-exported by `tray-icon`): Refresh, Settings…, Start with Windows (check item, wired in Task 7), Quit. Events via `MenuEvent::set_event_handler` → `invoke_from_event_loop`. Quit → `slint::quit_event_loop()`.
- [ ] **Step 6: Event loop.** `slint::run_event_loop_until_quit()` (keeps running with no window open). Add the release `windows_subsystem` attribute.
- [ ] **Step 7: Try it.** Run the `run-app` skill. Expected: icon appears in the tray, alternates number ↔ logo with a fade, hover shows the two-line tooltip, Refresh updates, Quit exits. Launching a second copy exits immediately.
- [ ] **Step 8: Error path.** Owner temporarily renames the credentials file and clicks Refresh: `!` icon + "Sign in to Claude Code to see usage". Owner renames it back, Refresh: numbers return.
- [ ] **Step 9:** Run the `check` skill.

---

### Task 6: Flyout window

**Files:**
- Modify: `ui/app.slint`, `src/main.rs`

**Interfaces:**
- Consumes: `State`, `refresh_tx` (Task 5); `display::*`.
- Produces: `Flyout` Slint component with properties `session-percent: int`, `session-reset: string`, `weekly-percent: int`, `weekly-reset: string`, `updated: string`, `message: string`, `stale: bool`, callback `refresh()`. Exported from `app.slint`.

- [ ] **Step 1: Layout** per the spec's flyout sketch: two labelled progress bars with percent and reset text, divider, updated text + refresh button; `message` line shown when non-empty; values greyed when `stale`. `import { ProgressIndicator, Button } from "std-widgets.slint";`, `no-frame: true`, `always-on-top: true`, ~280 px wide. Fluent style: `slint_build::compile_with_config("ui/app.slint", CompilerConfiguration::new().with_style("fluent".into()))`. Follows system light/dark by default.
- [ ] **Step 2: Open on left click.** `TrayIconEvent::Click { button: Left, button_state: Up, rect, .. }` → fill properties from `State` (recompute `updated` now), then show the window so its bottom-right sits 8 px above the icon's top and its right edge at the icon's center, clamped into the monitor's work area. Click while open → hide.
- [ ] **Step 3: Close behaviour.** Hide on focus loss and on Esc. Hide from the taskbar. Use Slint's winit backend hooks (`WinitWindowAccessor` for window events / focus, the backend's window-attributes hook for `with_skip_taskbar`); check the Slint docs for the exact names in the installed version.
- [ ] **Step 4: Refresh button** → `refresh_tx.send(())`; `apply_result` also updates the flyout if it's visible.
- [ ] **Step 5: Try it.** `run-app` skill. Expected: click opens flyout above the icon matching the sketch; numbers equal the tooltip; refresh updates "Updated just now"; clicking elsewhere closes it; looks right in both light and dark mode (owner toggles Windows theme).
- [ ] **Step 6:** Run the `check` skill.

---

### Task 7: Settings window and Start with Windows

**Files:**
- Modify: `Cargo.toml` (add `auto-launch`), `ui/app.slint`, `src/main.rs`

**Interfaces:**
- Consumes: `settings::{load, save, Settings, Animation}`, `restart_animation` (Task 5).
- Produces: `SettingsWindow` component: `animation-index: int` (0 fade, 1 switch, 2 off), `hold-seconds: int`, callback `changed()`.

- [ ] **Step 1: Window.** Title "Claude usage settings"; `ComboBox` (Fade / Switch / Off) and `SpinBox` (1–30) for hold time. Normal framed window. Small "About" section at the bottom with Slint's `AboutSlint` widget (attribution required by Slint's royalty-free license).
- [ ] **Step 2: Wire.** Menu "Settings…" shows it (bring to front if open). `changed` → update `State.settings`, `settings::save`, `restart_animation`. On save error, keep running and show the error under the controls.
- [ ] **Step 3: Start with Windows.** `AutoLaunchBuilder` with app name `claude-usage-tray` and `std::env::current_exe()`; check item reflects `is_enabled()` at startup; toggling calls `enable()`/`disable()` and resets the check from `is_enabled()`.
- [ ] **Step 4: Logo.** On startup load `config_dir()/logo.png` into the logo frame; tell the owner to drop their logo there.
- [ ] **Step 5: Try it.** `run-app` skill. Expected: changing animation/hold applies immediately and survives a restart (`settings.toml` written); Start with Windows survives sign-out/in (owner checks); logo shows after restart.
- [ ] **Step 6:** Run the `check` skill, then `cargo build --release` and confirm `target\release\claude-usage-tray.exe` runs with no console window.
