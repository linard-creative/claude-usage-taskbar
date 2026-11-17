# Model limits (M7) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show each per-model weekly limit (e.g. "Weekly, Fable") as an extra bar in the flyout and an extra tooltip line.

**Architecture:** `usage.rs` reads the response's `limits` list leniently into `Usage::models`. `display.rs` adds tooltip lines and a "same reset as weekly" check. `ui/app.slint` gets a `ModelRow` struct and a `for` loop of compact rows under Weekly; `main.rs::fill_flyout` fills it.

**Tech Stack:** Rust, serde/serde_json, chrono, Slint.

**Spec:** `docs/superpowers/specs/2026-11-18-model-limits-design.md`

## Global Constraints

- Icon color (`display::level`), `display::alerts`, the strip and the macOS menu bar text stay session + weekly only. Do not touch them.
- A missing, null or oddly shaped `limits` must never fail `parse_usage`; it gives `models: vec![]`.
- Model bars use the flyout's `stale` flag (grey when an update fails) like the other bars. No warning colors.
- Accent `#D87756` only for lit cells and focus/hover (existing `MatrixBar` already does this).
- Never print or log the token; fixtures stay token-free.
- Before done: `check` skill (fmt + clippy + tests).

## Review Focus

1. Model reset vs. weekly reset differ by fractions of a second in the real response (`09:00:00.466631` vs `09:00:00`). "Same reset" must compare to the minute, or every row shows a redundant reset line. Test in Task 2.
2. Windows truncates the tray tooltip at 128 UTF-16 units. Three models plus session and weekly must fit: model lines are `Fable 34%`, adding ` · resets …` only when the reset differs. Test in Task 2.
3. A `weekly_scoped` entry with `scope: null`, `model: null` or `display_name: null` is skipped, not a parse error. Test in Task 1.
4. A `limits` that is `null`, missing, or not a list still parses session and weekly. Test in Task 1.
5. The flyout grows with model rows. It is filled before `show()` so it is sized right. If a refresh adds a row while it is open, it may grow downward. Accepted; the owner checks it in Task 3.

---

### Task 1: Parse model limits

**Files:**
- Modify: `src/usage.rs` (`Usage`, new `ModelLimit`, tests)
- Modify: `src/display.rs` tests helper `u()` (add `models: vec![]`)

**Interfaces:**
- Produces: `pub struct ModelLimit { pub name: String, pub limit: Limit }` (derive `Clone, Debug, PartialEq`), and `Usage` gains `pub models: Vec<ModelLimit>`.

- [ ] **Step 1: Write the failing tests** in `usage.rs` tests:

```rust
#[test]
fn reads_model_limits_from_fixture() {
    let u = parse_usage(include_str!("../tests/fixtures/usage.json")).unwrap();
    assert_eq!(u.models.len(), 1);
    assert_eq!(u.models[0].name, "Fable");
    assert_eq!(u.models[0].limit.percent, 0.0);
    assert_eq!(u.models[0].limit.resets_at.unwrap().to_rfc3339(), "2026-11-19T09:00:00+00:00");
}

#[test]
fn odd_limits_give_no_models() {
    let base = r#""five_hour":{"utilization":1.0,"resets_at":null},"seven_day":{"utilization":2.0,"resets_at":null}"#;
    for limits in [
        "",
        r#","limits":null"#,
        r#","limits":{"a":1}"#,
        r#","limits":[{"kind":"weekly_scoped","percent":5,"scope":null}]"#,
        r#","limits":[{"kind":"weekly_scoped","percent":5,"scope":{"model":{"display_name":null}}}]"#,
        r#","limits":[{"kind":"session","percent":5,"scope":{"model":{"display_name":"X"}}}]"#,
    ] {
        let u = parse_usage(&format!("{{{base}{limits}}}")).unwrap();
        assert_eq!(u.weekly.percent, 2.0);
        assert!(u.models.is_empty(), "{limits}");
    }
}
```

- [ ] **Step 2:** `cargo test --lib usage` → FAIL (`no field models`).
- [ ] **Step 3: Implement.** On `Usage`: `#[serde(rename = "limits", default, deserialize_with = "model_limits")] pub models: Vec<ModelLimit>`. `fn model_limits<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ModelLimit>, D::Error>` deserializes a `serde_json::Value` and keeps entries with `kind == "weekly_scoped"`, a string at `scope.model.display_name`, and a number `percent`; `resets_at` is parsed as `DateTime<Utc>` or `None`. Anything else is skipped, never an error. Add `models: vec![]` to `display.rs` test helper `u()`.
- [ ] **Step 4:** `cargo test` → all pass.

### Task 2: Tooltip lines and "same reset" check

**Files:**
- Modify: `src/display.rs` (`tooltip`, new `same_reset`, tests)

**Interfaces:**
- Consumes: `Usage::models`, `ModelLimit` (Task 1).
- Produces: `pub fn same_reset(a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>) -> bool` (true when both `None`, or both set and under 60 s apart).

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn same_reset_ignores_seconds() {
    let t = Utc.with_ymd_and_hms(2026, 11, 19, 9, 0, 0).unwrap();
    assert!(same_reset(Some(t), Some(t + Duration::milliseconds(466))));
    assert!(same_reset(None, None));
    assert!(!same_reset(Some(t), None));
    assert!(!same_reset(Some(t), Some(t + Duration::hours(1))));
}

#[test]
fn tooltip_adds_short_model_lines() {
    let wk = Utc.with_ymd_and_hms(2026, 11, 23, 9, 0, 0).unwrap();
    let mut x = u(42.0, 18.0);
    x.session.resets_at = Some(now() + Duration::minutes(133));
    x.weekly.resets_at = Some(wk);
    let m = |name: &str, p, at| ModelLimit { name: name.into(), limit: Limit { percent: p, resets_at: at } };
    x.models = vec![m("Fable", 34.0, Some(wk)), m("Opus", 27.4, Some(wk)), m("Sonnet", 88.0, Some(wk + Duration::hours(1)))];
    let tip = tooltip(&x, now(), &Utc);
    assert_eq!(tip, "Session 42% · resets in 2h 13m\nWeekly 18% · resets Mon 09:00\nFable 34%\nOpus 27%\nSonnet 88% · resets Mon 10:00");
    assert!(tip.encode_utf16().count() < 128); // Windows cuts tooltips at 128
}
```

Keep `tooltip_two_lines` as is (no models → unchanged output).

- [ ] **Step 2:** `cargo test --lib display` → FAIL.
- [ ] **Step 3: Implement** `same_reset`, then in `tooltip` append one line per model: `"{name} {p}%"`, plus `" · {reset_phrase}"` when `!same_reset(model, weekly)`.
- [ ] **Step 4:** `cargo test` → all pass.

### Task 3: Model rows in the flyout

**Files:**
- Modify: `ui/app.slint` (new exported `struct ModelRow`, component `ModelLimitRow`, `Flyout` property + loop)
- Modify: `src/main.rs` (`fill_flyout`)
- Modify: `DESIGN.md` (flyout section), `docs/design-mock.html` (flyout gets one "Weekly, Fable" row), `docs/milestone.md` (M7 steps)

**Interfaces:**
- Consumes: `Usage::models` (Task 1), `display::same_reset` (Task 2), existing `display::icon_percent`, `display::reset_phrase` and the `reset` closure in `fill_flyout`.
- Produces: Slint `export struct ModelRow { label: string, percent: int, reset: string }`; `Flyout` gets `in property <[ModelRow]> models;`.

- [ ] **Step 1: Slint.** `ModelLimitRow inherits VerticalLayout` (spacing 10px): a `HorizontalLayout` with the label (14px, weight 600, `Theme.text`) and the percent `"{percent}%"` right-aligned (12px, `Theme.muted`); then the existing `MatrixBar` (left-aligned, `stale`/`shown`/`sweep` passed through); then, only `if reset != ""`, the reset text (12px, `Theme.muted`). In `Flyout`, inside the `if updated != ""` layout after the Weekly `Limit`: `for m in models: ModelLimitRow { … }`. Same 22px gap as between Session and Weekly.
- [ ] **Step 2: Rust.** In `fill_flyout`'s data arm, `f.set_models(ModelRc::new(VecModel::from(rows)))`, where each row is `ModelRow { label: format!("Weekly, {}", m.name).into(), percent: icon_percent(m.limit.percent).into(), reset: if same_reset(m.limit.resets_at, u.weekly.resets_at) { "".into() } else { reset(&m.limit) } }`.
- [ ] **Step 3: Docs.** `DESIGN.md` flyout sketch gets the model rows and one bullet with the "same reset" and plain-percent rules. The mock's flyout shows one "Weekly, Fable 34%" row. `docs/milestone.md` M7: replace "Plan written" with the three tasks.
- [ ] **Step 4:** `check` skill → fmt, clippy, tests clean.
- [ ] **Step 5: Owner run.** `scripts\test-app.cmd`; owner does the M7 checks in `docs/milestone.md` (bars match claude.ai Settings → Usage; tooltip; icon color unchanged; grey on failed update; flyout fully on screen).
- [ ] **Step 6:** Mark M7 `completed` in `docs/milestone.md` once the owner's checks pass. Commit only when the owner asks.
