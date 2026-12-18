# One icon on a pane tab, and a menu for everything else

Status: resolved

Resolved: the pane tab in `NativeWorkstationApp::show_terminal`
(`src/native_window.rs`) carries the pane number, the title menu and the X;
exclusion is a `Receives broadcast` checkbox in that menu and a `muted` label on
the tab.

Effort: M · Reports: 4, 6, 8

## Why

While a split broadcast, a pane tab carried three controls in a row: the title
picker, a 10-point frameless `X` that unbinds, and a 10-point frameless
`BROADCAST`/`PROHIBIT` glyph that excluded. Same size, same weight, same lack of
a frame, sitting adjacent — so the exclude toggle read as a second close button.
The report asks what it closes, which is the right question to ask before
clicking it.

Separately, the toolbar's *Copy screen*, *Maximize* and *Close pane* all act on
"the focused pane". On a session tab that is unambiguous; on a split it is a
thing the user has to work out from the layout while looking at a row of buttons
that says nothing about it.

## What

- The pane tab keeps exactly one icon: the X that unbinds.
- Its title is a menu: what to show here, a new local shell, *Receives
  broadcast*, zoom, stop showing this tab here, end this session.
- An excluded pane wears the word `muted`, not a glyph.
- Each pane wears its number — the one the broadcast Targets menu calls it by.
- *Copy screen* is a session tab's button only. *Maximize* and *Close pane*
  leave the toolbar for the pane's own menu. `Ctrl+Shift+Z` still zooms.

## Consequences

`close_active_pane` removed the pane slot along with its terminal, which is the
pre-viewport model and is wrong for a grid — the pane count is a whole shape.
It is replaced by `close_pane_session`, which ends the session and leaves the
pane blank, routed through `unbind_pane` + `close_terminal_tab` so the terminal
leaves by the one path that knows what leaving costs. `unbind_pane` therefore
became the place the activity baseline is corrected.
