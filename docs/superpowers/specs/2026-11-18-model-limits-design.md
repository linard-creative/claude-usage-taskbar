# Model limits (M7) — design

Date: 2026-11-18
Status: approved 2026-11-18

## Intent

Some models have their own weekly cap inside the overall weekly limit (today:
Fable, at 50% of the weekly allowance; Opus and Sonnet may follow). The owner
wants to see those in the flyout, the way the Claude app shows "Weekly, Fable /
Opus / Sonnet", so they can check before picking a model.

## Goals

- One extra row per model limit in the flyout, under Weekly.
- One extra tooltip line per model limit.
- Models appear and disappear on their own: whatever the endpoint lists is shown,
  no code change for a new model.

## Non-goals

- Tray icon color and "near a limit" / "limit reset" notifications stay about
  session and weekly only (owner's pick, 2026-11-18).
- The strip (style C) and the macOS menu bar text stay two numbers; no room.
- The per-tool breakdown (Claude Code / Cowork / Chats) is not shown.

## Anti-goals

- A missing or changed model-limits part of the response must never break the
  session and weekly numbers. It just means no model rows.
- Model rows follow the same stale rule as the rest: grey cells when an update
  fails, never shown as current.

## Approaches

| Approach | Trade-off | Outcome |
|---|---|---|
| **Read the `limits` list** (`kind: "weekly_scoped"`, name from `scope.model.display_name`, `percent`, `resets_at`) | Has every model with a name, including Fable; new models show up by themselves. | **Chosen** |
| Read the fixed `seven_day_opus` / `seven_day_sonnet` fields | No slot for Fable or future models; both are null for the owner today. | Rejected |

## What the user sees

Flyout, under Weekly (same matrix bar, same colors, no warning colors):

```
│ Weekly               Resets Fri 12:41│
│ ▮▮▮▮▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯  │
│ Weekly, Fable                     34%│  label left, percent right (plain text)
│ ▮▮▮▮▮▮▮▮▮▮▮▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯  │  matrix bar 50×4
│ Weekly, Sonnet                    88%│
│ ▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▯▯▯▯▯  │
│ Resets Sat 10:00                     │  only when it differs from Weekly's reset
```

Tooltip: one line per model after Weekly, e.g. `Fable 34%`, adding
` · resets Fri 12:41` only when it differs from Weekly's reset (Windows cuts
tooltips at 128 characters, so lines stay short).

The flyout only grows when there are model limits; with none it looks as today.

## Calls made (owner: check these)

- Model rows use plain-text percent, not dot-matrix numerals, to keep the
  flyout short with three models.
- Reset line is skipped when it equals Weekly's reset (same window today).
- A model entry without a name is skipped.
- Order: as the endpoint lists them.

## Left to the builder

- Exact spacing between model rows (follow `DESIGN.md` flyout rhythm); update
  `DESIGN.md` and `docs/design-mock.html` with the new rows.
- Add a model limit to a test fixture copy (the saved `usage.json` already has
  Fable at 0%) and test: parsing, a broken `limits` part still gives session and
  weekly, tooltip lines.
