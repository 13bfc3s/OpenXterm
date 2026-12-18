# Report mouse motion for drag-tracking modes

Status: resolved

Phase: 1 · Priority: P0 · Effort: M

Resolved: CHANGELOG, "Mouse dragging works in full-screen terminal applications"

## Problem

`?1002` (button-event tracking) and `?1003` (any-event tracking) are parsed and
stored (`src/term_screen.rs:763-767`, mapping 1002 to `MouseMode::Drag`) and the
UI reports them as supported, but no motion event is ever sent — so both behave
identically to `?1000`.

`encode_mouse_event` is defined at `src/term_screen.rs:301` and has exactly
three call sites, all in `src/native_window.rs`: `:9451` (press), `:9459`
(release), `:9469` (wheel, buttons 64/65). A repo-wide grep for the SGR prefix
`[<` finds only the encoder itself, so no other path fabricates mouse bytes.

Consequences: dragging a tmux pane border does nothing, vim visual-select by
drag does nothing, htop drag-to-reorder does nothing, and drag-scrolling in
`less` and `fzf` does nothing. The parity matrix lists mouse reporting as P0
explicitly "needed for vim, tmux, fzf, and modern shells".

## What to do

- Emit motion events while a button is held when `MouseMode::Drag` is active,
  with the button bits set and bit 32 (motion) added.
- Emit motion with no button held when `?1003` is active. Track `?1003`
  distinctly from `?1002` — they currently collapse to the same variant.
- Rate-limit to cell-boundary crossings, not raw pointer deltas, or the PTY
  floods.
- Keep the existing press/release pairing so a mid-drag Shift cannot strand a
  button (`src/native_window.rs:9394-9472`).

## Done when

- Dragging inside an application that has set `?1002` produces motion reports
  with correct cell coordinates in both SGR and X10 encodings.
- `?1003` reports motion with no button held; `?1000` still reports none.
- Motion is emitted once per cell crossed, not per pointer event.
