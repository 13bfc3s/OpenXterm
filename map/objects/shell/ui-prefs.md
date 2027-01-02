---
type: object
cluster: shell
universe: live
status: verified
verified: 2026-12-17 @ c0ef2e0
entity: src/ui_prefs.rs
description: "Persisted UI preferences (`prefs.json`): theme, scale, bell, reduce motion, OSC 52 policy, fonts"
---

# ui-prefs

Persisted UI preferences (`prefs.json`): theme, scale, bell, reduce motion, OSC 52 policy, fonts.

## Why this shape

Every field has a default and clamp so an old or hand-edited file still loads.

## Shape

- `UiTheme`: `src/ui_prefs.rs:55`
- `Osc52Policy`: `src/ui_prefs.rs:336`
- settings catalog: `src/controllers/settings_catalog.rs:83`
- which look the window wears `look()`: `src/ui_prefs.rs:1204`
- the modern look's drawing `skin(ctx)`: `src/native_window/skin.rs:62`

## Connected to

- **joins:** [term-render](../terminal/term-render.md) (scheme), `src/native_window/visuals.rs`
- **looks-like-but-is-not:** [workspace-state](workspace-state.md): layout, not preferences

## If you change this

- **Hits:** `tests/ui_prefs.rs`, `src/native_window/app_settings.rs`.
- **Does not hit:** Sessions.

## Surfaces

| Surface | Role |
|---|---|
| settings window | user writes |

## See

- Source: `src/ui_prefs.rs`
