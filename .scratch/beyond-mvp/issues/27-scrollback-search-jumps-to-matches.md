# Scrollback search jumps to matches

Status: resolved

Phase: 5 · Priority: P2 · Effort: M · Triaged from the deferred backlog, 2026-12-17

## Problem

Terminal search (`search_results` in `src/native_window/pane_paint.rs`)
replaces the pane with a list of matching lines. There is no way to see a match
in place, step to the next or previous one, or see which part of the line
matched. It also rebuilds every styled line of the scrollback on every frame
while the search is open.

## What to do

- Keep the terminal visible and highlight matches in place; Enter and
  Shift+Enter (and F3 / Shift+F3) step through them, scrolling each into view;
  show "3 of 12".
- Put the matching (which cells, in which lines) in `src/controllers/`, with
  tests, and recompute only when the query or the terminal's output changes.

## Done when

- A search shows its matches highlighted in the scrollback and steps between
  them.
- An idle open search costs no per-frame scrollback copy.

## Resolution

2026-12-17. `controllers::terminal_search` finds matches in cell columns (wide
characters line up) and steps through them, with 4 tests in
`tests/terminal_search.rs`. The pane stays visible while searching. Matches are
painted in place, yellow with the current one orange
(`term_render::mark_search_matches`), and the current one is scrolled to the
middle of the pane. They are recomputed only when the query, the output or the
scrollback's shape changes. The toolbar shows "3 of 12" with ▲/▼; Enter or F3
goes to the previous (older) match, Shift+Enter or Shift+F3 to the next. The
old list-of-lines view (`search_results`) is gone. Mouse selection is still off
while a query is open, as before. Not checked in a running window.
