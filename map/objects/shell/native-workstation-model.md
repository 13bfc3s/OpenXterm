---
type: object
cluster: shell
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/native_window/model.rs
description: "The workstation's non-egui state: section, status, session store, transfer queue"
---

# native-workstation-model

The workstation's non-egui state: section, status, session store, transfer queue.

## Why this shape

Testable without a display; `tests/native_window.rs` drives it directly.

## Shape

- struct: `src/native_window/model.rs:6`

## Connected to

- **owned-by:** [native-workstation-app](native-workstation-app.md)
- **owns:** [session-store](../sessions/session-store.md)

## If you change this

- **Hits:** `tests/native_window.rs`.
- **Does not hit:** Pane layout.

## Surfaces

| Surface | Role |
|---|---|
| app | field `model` |

## See

- Source: `src/native_window/model.rs`
