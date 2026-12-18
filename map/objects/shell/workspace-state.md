---
type: object
cluster: shell
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/workspace_state.rs
description: "Persisted workspace layout (`workspace.json`): tabs, splits, panes, origins"
---

# workspace-state

Persisted workspace layout (`workspace.json`): tabs, splits, panes, origins.

## Why this shape

Autosave never replaces a saved layout with an empty one while the restore offer is still open (`may_overwrite`), so declining to restore yet cannot wipe the saved tabs.

## Shape

- `WorkspaceTab`: `src/workspace_state.rs:111`
- autosave: `src/controllers/workspace_autosave.rs:78`
- migration: `src/controllers/workspace_migration.rs:34`

## Connected to

- **joins:** [terminal-workspace](../terminal/terminal-workspace.md)

## If you change this

- **Hits:** `tests/workspace_state.rs`, `tests/workspace_migration.rs`, `src/native_window/app_workspace_restore.rs`.
- **Does not hit:** Running terminals.

## Surfaces

| Surface | Role |
|---|---|
| `app_persist.rs` | writes |

## See

- Source: `src/workspace_state.rs`
