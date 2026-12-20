# Claude usage tray

A personal Windows 11 + macOS tray app in Rust that shows Claude Pro plan usage
(5-hour session and weekly limit). Design: `docs/superpowers/specs/2026-11-17-claude-usage-tray-design.md`;
macOS: `docs/superpowers/specs/2026-11-17-macos-support-design.md`.
Plans live in `docs/superpowers/plans/`.
Visual design (pixel matrix look, colors, radii, flyout and strip layout):
`DESIGN.md`. Follow it for any UI change; mock in `docs/design-mock.html`.

## Working with the owner

- The owner is new to Rust and builds personal apps; they don't want a Rust
  course. Claude writes the code. Explain only what they need to run, check, or
  decide, in plain words, and give the exact command to run.
- **Before writing or changing any code, invoke the `ponytail:ponytail` skill.**
- Git: the repo is on GitHub (`origin`, branch `main`). Commit only when the
  owner asks, and never push without asking. Code moves between the Windows PC
  and the Mac through git: commit and push on one, `git pull` on the other.

## Commands

- Build and run (debug): `cargo run`
- Release build: `cargo build --release` → `target\release\claude-usage-tray.exe`
- Tests: `cargo test`
- Owner's manual test (Windows): `scripts\test-app.cmd` (build release + start in tray), `scripts\test-app.cmd stop`
- Owner's manual test (Mac): `scripts/test-app.sh` (build release, make the .app,
  sign it ad-hoc, open it), `scripts/test-app.sh stop`. Build only, into
  `output/Claude Usage.app`: `scripts/build.sh`.
- Full check before calling work done: the `check` skill (fmt + clippy + tests)

## Project skills (`.claude/skills/`)

- `check`: format, lint, and test; run before saying a change is done.
- `run-app`: stop any running copy, build, and launch the tray app.
- `usage-fixture`: call the usage endpoint once and save the response as the
  test fixture (use when starting the parser or when the endpoint changes).

## Hard rules

- Only ever **read** the login: `%USERPROFILE%\.claude\.credentials.json` on
  Windows; on macOS the Keychain item `Claude Code-credentials` (read via
  `/usr/bin/security`, falling back to `~/.claude/.credentials.json`). Never
  write, refresh, or copy it. When it has expired, the app may start Claude
  Code (`claude auth status`, then `claude -p hi --model haiku`), hidden, at
  most once an hour, so Claude Code renews it; the app itself still only reads.
  When there is no login, the panel's Sign in button opens a terminal running
  `claude auth login`: only on a click, never by itself.
- Send the access token only to `https://api.anthropic.com`. Never print or log
  it, and keep it out of fixtures, test files, and error messages.
- Never show failed or stale data as current: every number in the flyout shows
  its "updated" time, and the icon goes grey when an update fails.
- After moving the exe (or the .app on macOS), untick and re-tick Start with
  Windows ("Start at login" on macOS): the Run key / LaunchAgent points at the
  copy that set it, but the menu only checks that it exists.
- Theme accent is `#D87756`, used only for lit cells and focus/hover.
  Containers and controls use 10–25px corner radius (see `DESIGN.md`).

## Stack

Slint (Fluent style) for windows, `tray-icon` for the tray and menu, `ureq`,
`serde`/`serde_json`/`toml`, `dirs`, `tiny-skia` + `ab_glyph` for icon frames,
`auto-launch`. Slint's event loop runs on the main thread; background work
reports back with `slint::invoke_from_event_loop`.
