---
type: object
cluster: shell
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/native_window/app_state.rs
description: "The egui app: core state plus 16 per-concern groups (`state_<concern>.rs`); methods split by area into `src/native_window/app_<area>.rs`"
---

# native-workstation-app

The egui app: core state plus 16 per-concern groups (`state_<concern>.rs`); methods split by area into `src/native_window/app_<area>.rs`.

## Why this shape

egui is immediate-mode, so every frame calls into this struct; decisions are kept out of it (controllers) so it stays a drawing shell.

## Shape

- struct: `src/native_window/app_state.rs:78`
- frame loop: `src/native_window/app_frame.rs:5`
- module list: `src/native_window/mod.rs:87`
- index-holding state: `src/native_window/state_terminal.rs:67`
- layout rule: `docs/architecture/module-boundaries.md:18`

## Connected to

- **owns:** [terminal-workspace](../terminal/terminal-workspace.md), [native-workstation-model](native-workstation-model.md)
- **joins:** every [controller](controllers.md)
- **looks-like-but-is-not:** [native-workstation-model](native-workstation-model.md): the non-egui part

## If you change this

- **Hits:** Whatever area file you touch; a new field goes in the group for its concern (ADR 0004); `tests/native_window.rs` for public helpers.
- **Does not hit:** Adapters and domain modules: they never import the shell.

## Surfaces

| Surface | Role |
|---|---|
| `src/main.rs` | starts it via `run_native_workstation` |

## See

- Source: `src/native_window/app_state.rs`
