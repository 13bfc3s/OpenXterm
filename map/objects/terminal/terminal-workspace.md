---
type: object
cluster: terminal
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/native_window/panes_model.rs
description: "The live tabs/panes/splits layout: `TerminalStore` owns terminals by id, `TerminalTab` holds `Pane`s that name them"
---

# terminal-workspace

The live tabs/panes/splits layout: `TerminalStore` owns terminals by id, `TerminalTab` holds `Pane`s that name them.

## Why this shape

Panes name terminals rather than own them, so a terminal can move between tabs and panes without being restarted; the remapping rules live in controllers so they are testable.

## Shape

- `TerminalStore`: `src/native_window/panes_model.rs:46`
- `Pane`: `src/native_window/panes_model.rs:155`
- `TerminalTab`: `src/native_window/panes_model.rs:185`
- pane rules: `src/controllers/pane_layout.rs:19`
- split rules: `src/controllers/split_layout.rs:116`

## Connected to

- **owns:** [embedded-terminal](embedded-terminal.md) (by id)
- **owned-by:** [native-workstation-app](../shell/native-workstation-app.md)
- **joins:** [workspace-state](../shell/workspace-state.md) persists it
- **looks-like-but-is-not:** `WorkspaceTab` in `src/workspace_state.rs`: the saved form, not the live one

## If you change this

- **Hits:** `src/native_window/app_panes.rs`, broadcast targets, workspace snapshot/restore, `tests/pane_layout.rs`, `tests/split_layout.rs`, `tests/terminal_store.rs`.
- **Does not hit:** The screen contents ([term-screen](term-screen.md)).

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_panes.rs` | writes |
| `src/native_window/app_terminal_view.rs` | reads |

## See

- Source: `src/native_window/panes_model.rs`
