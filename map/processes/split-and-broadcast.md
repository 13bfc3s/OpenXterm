---
type: process
status: verified
verified: 2026-12-17 @ 8608798
description: "A tab splits into panes; typed or pasted input can go to every pane"
consumes: [../objects/terminal/terminal-workspace.md]
produces: [../objects/terminal/terminal-workspace.md]
---

# split-and-broadcast

A tab splits into panes; typed or pasted input can go to every pane.

## Input → Movement → Output

Input is a split or broadcast toggle. Panes are added and remapped by controller rules. Output is the new layout and, with broadcast on, input copied to each target.

## Why this shape

Remapping four pane-indexed vectors together is the known hazard (ticket 18); the rules are in `controllers::pane_layout`.

## Steps

1. Open/add split: `src/native_window/app_panes.rs:155`
2. Broadcast targets: `src/controllers/broadcast_targets.rs:28`
3. Deliver paste: `src/native_window/app_paste.rs:49`

## If you change this

- **Hits:** Pane focus, workspace snapshot.
- **Does not hit:** Terminal screens.

## See

- Objects: [terminal-workspace](../objects/terminal/terminal-workspace.md)
