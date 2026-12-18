# Orientation cycling, grid geometry, blank cells, and 24 panes

Status: resolved

Effort: L · Blocked by: 03

## Why

The geometry model is one-dimensional: `split_fractions: Vec<f32>` (`2914`),
`pane_size_for_split` (`2963`) and `pane_divider` (`2980`) each divide a single
axis. And `MIN_PANE_FRACTION = 0.1` with `can_split_panes`
(`pane_layout.rs:151`) caps a tab at 10 panes, with a user-visible error at
`8055`. The feature asks for a third orientation and 24 panes.

## What

- `Orientation { Columns, Rows, Grid }`; `PaneSplitDirection` and the persisted
  `WorkspaceSplitDirection` (`workspace_state.rs:28`) both gain the variant, with
  a migration for saved workspaces.
- An orientation button on the split tab showing `[ | ]` / `[—]` / `[-|-]`,
  cycling Columns → Rows → Grid. Bindings survive the cycle.
- Grid fills row-major into `ceil(sqrt(n))` columns; trailing cells blank, so
  three panes in grid is 2×2 with one blank.
- Pane count bounded 1..=24 by an explicit rule, not by a minimum fraction.
  Dividers may still enforce a minimum *while dragging*.

## Done when

`controllers/split_layout.rs` + `tests/split_layout.rs` cover cycling, add/remove
bounds, grid dimensions, which cells are blank, and both fraction models.
