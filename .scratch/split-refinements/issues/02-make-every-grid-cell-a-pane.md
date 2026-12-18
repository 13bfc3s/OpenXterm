# Make every cell a grid draws a pane

Status: resolved

Resolved: `min_panes_for`, `grid_pane_count`, `pane_count_for`,
`pane_count_after_add`/`_remove` and `can_add_pane_in`/`can_remove_pane_in` in
`src/controllers/split_layout.rs`, tested in `tests/split_layout.rs`; applied by
`TerminalTab::new_split`, `fit_panes_to_orientation`, `add_split_pane` and
`remove_split_pane`.

Effort: M · Reports: 1

## Why

The draw path iterates `grid_cells(count)`, not the pane count, and paints the
cells past the last pane as filler that "takes no interaction at all". Filler
wears the pane background and the pane border, so it is indistinguishable from
a blank pane — and a blank pane is bindable while filler is not. A two-pane grid
was half cells you could use and half cells that ignored you.

## What

- A grid's floor is `MIN_GRID_CELLS` (4) panes, not 4 *cells*.
- A grid's pane count is a whole shape: 4, 6, 9, 12, 16, 20, 24.
- (+) and (−) step between rungs. Five equal cells do not tile a rectangle.
- Cycling onto a grid pads up to the shape with blank panes, and never rounds
  down — a pane may hold a session, and the orientation button must not unbind
  one.

The cap keeps one filler cell: 24 panes want a 5x5 and 24 is stated.

## Where it bites

`can_add_pane`/`can_remove_pane` had no orientation, so the shell's (+)/(−) and
their enabled states all had to learn one. `remove_split_pane` became a loop,
because a grid gives back a whole row — each dropped pane still returns its
terminal to the strip one at a time, through `unbind_pane`.
