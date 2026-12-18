# Persist and restore split tabs

Status: resolved

Effort: M · Blocked by: 04

## Why

A saved tab is `WorkspaceTabLayout { panes: Vec<TabOrigin>, active_pane,
split_direction }` (`workspace_state.rs:35`) — one *spawn recipe* per pane.
Restore reopens one tab per saved pane (`restore_workspace`, `6802`) and
concatenates the parallel vectors (`merge_restored_panes`, `5779`). The whole
path is built on pane == spawned process.

## What

- Persist terminals once, and a split tab as orientation + fractions + which
  terminal each pane is bound to.
- Migrate existing saved workspaces; a pre-migration file must still restore.

## Done when

A split tab with three bound panes and one blank, in grid, survives a restart.
