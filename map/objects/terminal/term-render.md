---
type: object
cluster: terminal
universe: live
status: verified
verified: 2026-12-17 @ 42964e2
entity: src/term_render.rs
description: "Turns styled cells into egui text layouts; owns terminal colour schemes (`TermTheme`)"
---

# term-render

Turns styled cells into egui text layouts; owns terminal colour schemes (`TermTheme`).

## Why this shape

Colour resolution (indexed, truecolor, bold-as-bright) is pure and tested apart from egui painting, so a scheme change is checkable without a display.

## Shape

- `TermTheme`: `src/term_render.rs:13`
- `builtin_themes`: `src/term_render.rs:108`
- `line_layout`: `src/term_render.rs:168`

## Connected to

- **joins:** [term-screen](term-screen.md) (input), [ui-prefs](../shell/ui-prefs.md) (chosen scheme)
- **looks-like-but-is-not:** `UiTheme` in [ui-prefs](../shell/ui-prefs.md): that is the window chrome theme

## If you change this

- **Hits:** Every terminal pane's colours; scheme import/export in `controllers::scheme_io`; `tests/term_render.rs`, `tests/theme_contrast.rs`.
- **Does not hit:** Window chrome colours: those come from `src/native_window/visuals.rs` (Legacy look) and `src/controllers/look.rs` (modern look).

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_terminal_pane.rs` | reads |
| settings > appearance | user picks a scheme |

## See

- Source: `src/term_render.rs`
