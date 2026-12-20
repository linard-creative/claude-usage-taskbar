# Design: pixel matrix

The look for the flyout (style B) and the strip (style C). Usage is drawn as
small square cells on a grid, like an LED dot-matrix panel: lit cells are
used, dim cells are what's left. Mock to view in a browser: [docs/design-mock.html](docs/design-mock.html).

Status: M4, built 2026-11-17. Settings window: M6, built and checked 2026-11-17.
The tray icon keeps its current look.

## Principles

- **The grid is the one bold thing.** Bars and the big session number are
  made of cells. Everything else (labels, reset times, button) stays quiet
  system text.
- **One accent, used for data only.** `#D87756` lights cells. It is not used
  for backgrounds, headings, or button fills.
- **Grey means old.** When an update fails, every lit cell turns grey. Never
  show old numbers in the accent color (hard rule in CLAUDE.md).
- **Same scale everywhere.** Both bars use the same grid size, so 40% session
  and 40% weekly are the same length.

## Color tokens

Follows the Windows light/dark setting (on macOS, the macOS one). Dark is the main theme.

| Token | Dark | Light | Used for |
|---|---|---|---|
| `accent` | `#D87756` | `#D87756` | Lit cells, focus ring, button hover border |
| `surface` | `#1F1B19` | `#F6F4F3` | Flyout and strip background |
| `surface-raised` | `#2A2522` | `#FFFFFF` | Refresh button |
| `cell-off` | `#322C29` | `#E4DDD9` | Unlit cells |
| `cell-stale` | `#6A625D` | `#B3AAA4` | Lit bar cells after a failed update |
| `text` | `#F3EEEA` | `#1F1B19` | Labels, messages |
| `text-muted` | `#A69C95` | `#6E655F` | Reset times, "Updated…", stale numeral cells |
| `border` | `#3B3430` | `#DDD5D0` | Window outline, divider |

Contrast: accent cells are 4.5:1 on dark surface and 3.4:1 on light (graphics
need 3:1). Text never sits on the accent.

## Type

- System font: Segoe UI Variable (Slint's Fluent default). No bundled font.
- Label: 14px semibold. Body/message: 14px. Small (reset, updated, strip): 12px.
  Strip age: 11px.
- Numbers are drawn as cells, not text, in the flyout (see Numerals).

## Shape

Radius has a hierarchy; containers and controls stay within 10–25px.

| Element | Radius |
|---|---|
| Flyout window | 20px |
| Strip | 12px |
| Refresh button | 12px |
| Cells | 1px (pixels stay square-ish, like the reference grid) |

No inner cards. Sections are separated by space; one 1px divider sits above
the footer.

## Components

### Matrix bar

- Grid: **50 columns × 4 rows**, cell 4px, gap 1px (249 × 19 px).
- Each column = 2%, each cell = 0.5%. Lit cells = `round(percent × 2)`.
- Fills column by column, left to right; inside a column, bottom row first.
  So the edge of the fill rises like a level, not a jagged line.
- Strip version: **10 columns × 2 rows**, cell 3px, gap 1px (39 × 7 px): each
  column is 10%, each cell 5%. Kept short so the strip stays compact.

### Numerals

- 5×7 dot-matrix glyphs for `0–9` and `%`, one blank column between glyphs.
- Glyph cells that are off show `cell-off` at 40% opacity, so the number reads
  as lit on a panel without clutter.
- Session: cell 5px, gap 1px (41px tall). Weekly: cell 3px, gap 1px (27px tall).
- Glyph bitmaps are in `docs/design-mock.html` (`GLYPH`); copy them as-is.

### Flyout (style B)

Width 290px, padding 20px.

```
╭──────────────────────────────────────╮
│ Current session      Resets in 2h 12m│  label left, reset right (muted)
│ █ █ █  (94% in 5px cells)            │  10px gap above and below
│ ▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▯▯▯  │  matrix bar 50×4
│                                      │  22px
│ Weekly               Resets Thu 17:00│
│ ▪▪▪  (13% in 3px cells)              │
│ ▮▮▮▮▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯  │
│                                      │  22px
│ Weekly, Fable                    34% │  one row per model limit
│ ▮▮▮▮▮▮▮▮▮▮▮▮▮▮▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯▯  │  matrix bar 50×4, no numeral
│ Couldn't update. Last updated 12 min │  only when there is a message
│ ──────────────────────────────────── │  divider: 20px above, 14px below
│ Updated 1 min ago                (↻) │
╰──────────────────────────────────────╯
```

- Model rows ("Weekly, <model>") show a plain percent (right, muted) instead of
  the pixel numeral. The reset line appears only when the model resets at a
  different time than Weekly; same reset (under 60 s apart) shows none.
- Everything left-aligned except the reset time, the model percent and Refresh (right).
- Refresh: icon only, 32 × 32px, `surface-raised`, 1px `border`; hover and
  keyboard focus show the accent. The icon is the refresh glyph `E72C` from
  Segoe Fluent Icons (built into Windows 11), 14px, in `text`. Screen readers
  still say "Refresh". After a manual Refresh the icon spins for 1.5 s, then the
  button is disabled for 15 min: no background, icon at 30%, no accent on
  hover, clicks ignored. Under the "Updated" text a second muted 12px line says
  `Refresh in 12 min` (rounded up). The tray menu item is greyed out and reads
  `Refresh (in 12 min)`.
- No warning colors in the flyout. The tray icon ring already shows
  amber/red; the flyout stays one color.

### Strip (style C)

Two rows like the taskbar clock. 40px tall (was 28), about 210px wide,
vertically centered on the taskbar as today.

**Pixel bars** (owner's pick, 2026-11-17)

```
╭─────────────────────────────────╮
│ Session ▮▮▮▮▮▮▮▮▮▯ 94%          │
│ Week    ▮▯▯▯▯▯▯▯▯▯ 13%   2m ago │
╰─────────────────────────────────╯
```

Matches the flyout bars, so the two styles feel like one app. Pixel rings
(option B in the mock) were considered and not chosen: the number inside
was too small.

### Settings (M6, owner's pick 2026-11-17)

Native title bar (Windows draws it dark on its own); 380px wide, `surface`
background, padding 20px (16px top). Same tokens as the flyout, no inner cards.

```
Display                                    14px semibold heading
[ Icon + tooltip | Icon + panel | Strip on taskbar ]   full width
Show update and reset time            (▪▪)
Taskbar strip only                         12px muted hint
                                           24px between groups
Tray icon
Animation              [ Fade | Switch | Off ]
Hold time                   (−)  3 s  (+)

Notifications
Near a limit                          (▪▪)
Notify at                              80%
▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▯▯▯▯▯▯▯▯▯
When a limit resets                   (▪▪)
──────────────────────────────────────
Start with Windows                    (▪▪)
Made by linardcreative                     12px muted
```

- **Pick-one buttons** replace dropdowns: `surface-raised` track, 12px radius,
  1px `border`; chosen segment `cell-off` fill (10px radius) and `text`, others
  `text-muted`; hover/focus border in accent.
- **LED switch**: 40 × 22px pill (11px radius), `surface-raised`, 1px `border`.
  The knob is a 2×2 block of 4px cells: `cell-stale` on the left when off,
  accent on the right when on (it's a lit cell, so accent is allowed).
- **Hold time**: −/+ are the 32px Refresh-style buttons; 1–30 s.
- **Notify at**: the one bold piece. A 68 × 4 bar of 4px cells (fills the
  339px content width), lit up to the threshold. Click, drag, or arrow keys
  set it; kept within 50–99. Lit cells are `cell-stale` while "Near a limit"
  is off. Screen readers get a slider.

## macOS

- **Text in menu bar** replaces the strip (style C). No strip window; the
  menu bar icon shows plain text next to it: `42% · 18%` (session · week);
  when an update failed and old numbers are shown, `42% · 18% · 12m ago`
  (icon goes grey); `Loading…` before the first poll; a short reason such as
  `Sign in to Claude Code` when there are no numbers (same texts as the
  Windows strip). Styles A and B show no text.
- Refresh icon: the glyph `↻` in the system font (Segoe Fluent Icons doesn't
  exist on the Mac). Windows keeps `E72C`.
- Light/dark follows the macOS appearance. Colors and radii are unchanged.
- The open sweep is skipped when macOS "Reduce motion" is on.

## States

| State | Flyout | Strip |
|---|---|---|
| Current data | Lit cells in accent | Lit cells in accent |
| Update failed, old data | Bar cells `cell-stale`, numeral cells `text-muted`, message above divider | Lit cells `cell-stale`, % in `text-muted`, age still shown |
| No data at all | No grids; message only (as today) | Message text only (as today) |
| Signed out | Message, then a Sign in button (88 × 32px, styled like Refresh, 14px text), then `Or run this in a terminal:` (12px muted) over the command (12px `text`, selectable) | `Sign in to Claude Code` |

## Motion

One moment only: when the flyout opens, lit bar cells switch on column by column,
left to right, 8ms per column (about 0.4s for a full bar). Off cells and text
appear at once. Skip it when Windows "Animation effects" is off.

Strip text (owner's pick, 2026-11-17): the age (`2m` over `ago`) and the
session time left (`resets` over `2h 13m`), two lines each, take turns every
4s with a 400ms cross-fade, in a fixed 40px slot so the strip doesn't change width. No fade when "Animation
effects" is off; age only when the reset time is unknown or passed. The
"Show update and reset time" setting (taskbar strip only) hides both and the
strip shows just the bars, except that stale numbers still show their age. Nothing
else animates.

## Building it in Slint (notes for M4)

- Bar: a `for i in cols * rows` repeater of `Rectangle`s inside a fixed-size
  parent; position from `mod(i, cols)` and `floor(i / cols)`; lit when
  `col * rows + (rows - 1 - row) < lit-count`. No Rust change needed.
  `session-percent` is an int, so a bar moves 2 cells per 1%; fine.
- Numerals: Rust builds the `[bool]` cell list (and column count) from the
  percent text, with a unit test; Slint draws it with the same repeater.
- Sweep: `animate background { delay: col * 8ms; }` on lit cells, triggered by
  a property set when the flyout opens.
- Rounded window: a transparent, frameless Slint window with a 20px rounded
  `Rectangle` inside. **Check this first**: if the renderer can't make the
  window transparent, Windows' own rounded corners are only 8px, which breaks
  the 10px minimum.
- Accessibility: each bar and numeral gets `accessible-role: progress-indicator`
  and its percent as the accessible value; Refresh keeps keyboard focus.
