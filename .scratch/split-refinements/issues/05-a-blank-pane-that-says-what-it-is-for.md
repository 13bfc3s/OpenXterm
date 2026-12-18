# A blank pane that says what it is for, and can fill itself

Status: resolved

Resolved: blank panes read *Choose a session* and paint a centered hint;
`open_local_terminal_in_pane` in `src/native_window.rs`, covered by
`a_blank_pane_can_start_a_shell_of_its_own`.

Effort: S · Reports: 8

## Why

A fresh split tab is a screen of identical dark rectangles. The only control
that fills one is an 11-point label on a pane tab reading "Blank" — accurate,
and it tells a first-time reader nothing about the fact that the label *is* the
control.

Worse, it could be a dead end. A user with one terminal open who clicks Split
and then (+) reaches panes whose picker says "No other tabs to show here", with
nothing in the layout offering a way to make one.

## What

- A blank pane's tab reads *Choose a session*; its body says
  *Empty pane — pick a session from the menu above*.
- Its menu offers **New local shell**, spawning into that pane.

Written as spawn-then-bind so the terminal reaches the pane through
`bind_pane`, the one route that keeps a terminal in exactly one place. A spawn
that fails pushes no tab, which is what the length check asks about rather than
assuming.
