# Split refinements: what shipped, and what using it is actually like

Status: resolved

Written 2026-09-17 against `319e964` (main), after the `split-viewports` feature
landed in full. It does not supersede that spec — every decision in it still
holds. It records the seven things a user found wrong once the feature was in
front of them, and what each one turned out to be.

## What the user reported

Verbatim, so the intent is not lost in paraphrase:

> There have been a few regressions since last merge to main regarding the
> Split function.
>
> 1. when in grid view, there should be no fewer than 4 tabs available.
> 2. any resize causes the terminal to redraw at a newline or repeat the same
>    line? I'm not sure but it looks weird.
> 3. when in split mode, broadcast should be a bit more visible. A full sized
>    checkbox next to the tab with the title "Enable Broadcast". I like the icon
>    but it doesn't stand out enough.
> 4. When broadcast mode is enabled, there is a second X icon in the tab that
>    will also close it?
> 5. when connecting a tab to split mode, the other panes resize causing the
>    terminals to redraw and do the newline thing.
> 6. in split mode, we don't need copy screen, maximize, close pane.
> 7. broadcast should be next to split in the top row buttons as they will
>    often be used together
> 8. using split still feels clunky. Is there any UX/UI changes that need to be
>    made that can refine the experience?

(The report numbered two items `3`; they are separated here.)

## The one that was not a UI problem

Reports 2 and 5 are the same bug, and it is in the terminal, not in the layout.

`TermScreen::resize` shrank the grid by taking rows **off the top** and pushing
them into scrollback, whatever was on them and whatever was below the cursor.
A shell sitting at a prompt with an empty screen under it therefore had its
prompt scrolled into history to make room for blank rows nothing was using —
and then redrew that prompt live when the pty's `SIGWINCH` reached it. The
prompt was in two places at once. That is the repeated line.

It fires on every resize, so:

- **Report 2** is the window, or a divider drag: once per frame of the drag.
- **Report 5** is binding a tab into a pane. The terminal goes from a
  full-window tab to one cell of a grid in a single step, and a strip that
  loses a tab can unwrap a row, which resizes every *other* pane by one row at
  the same moment. Both are resizes, so both duplicated a line.

Neither has anything to do with panes. Fixing the screen fixes both, and fixes
the same artifact on a plain window resize with no split open at all.

**Decision.** Shrinking gives back *unused* rows first: drop blank rows from
the bottom while there are any below the cursor, and only scroll content off
the top once the screen genuinely cannot hold it. A shrink and a re-grow then
round-trip exactly in the ordinary case, which is what a divider drag is, a
frame at a time. A full screen still scrolls, because that is what it means.

Rejected: reflowing rows into the new width, and pulling rows back out of
scrollback on grow. Both are larger changes, and the second one double-records
lines into on-disk history — a line that scrolled out, came back, and scrolled
out again would be logged twice.

## The grid cell that was not a pane

Report 1. The original feature said a grid with fewer than four panes "leaves
the missing panes blank", and the draw path did exactly that: it iterated the
*shape* and painted the cells past the last pane as filler. Filler looks
identical to a blank pane — same background, same border — and is the one thing
on screen that cannot be bound to. Clicking it did nothing, because there was
nothing there to click.

**Decision.** A grid holds at least four panes, and its pane count is always a
whole shape: 4, 6, 9, 12, 16, 20, 24. (+) and (−) step between rungs, because
five equal cells do not tile a rectangle and a grid that stopped at five would
be back to drawing filler. Every cell a grid draws is now a pane.

One filler cell survives, at the top: 24 panes want a 5x5, and the cap is a
stated 24. That is the only one left in the program.

Cycling onto a grid *pads* the tab up to four. It never rounds down — a pane may
hold a session the user put there, and the orientation button must not unbind
one.

## The second X

Report 4. There was no second X. While a split was broadcasting, each pane's
tab carried the picker, an X that unbinds, and a third control: a 10-point
`BROADCAST`/`PROHIBIT` glyph button. At that size, next to a 10-point X, in the
same weight and the same frameless style, it read as another close button — and
the one it sat beside does something destructive-sounding, so the guess was
worth not making.

**Decision.** The pane tab carries one icon. Everything else moved into a menu
on the pane's own title, where each entry is a sentence: what to show here, a
new local shell, *Receives broadcast*, zoom, stop showing, end the session.
Exclusion says so in words — a pane the broadcast skips wears `muted` — because
a glyph is what caused this.

## The rest

- **Report 3 + 7.** Broadcast is now a full checkbox, *Enable Broadcast*, sitting
  with the split controls rather than five buttons away past Options and
  Snippets. A broadcasting split also wears an amber frame, in the same color as
  the target count, so the state survives a toolbar too narrow to show it.
- **Report 6.** *Copy screen*, *Maximize* and *Close pane* were all "the focused
  pane", and a split is the one place where which pane that is has to be worked
  out from the layout. They are gone from the toolbar in split mode. Zoom and
  end-session moved onto the pane they act on; `Ctrl+Shift+Z` still zooms.
- **Report 8.** A blank pane said "Blank" and nothing else, so a fresh split was
  a screen of identical dark rectangles. It now says what it is for, its tab
  reads *Choose a session*, every pane wears the number the Targets menu calls
  it by, and — the dead end — a pane can start a local shell of its own, so a
  user with nothing else open can build a split from scratch.

## Non-goals

- Reflow on resize. Out of scope, and the alternate screen (vim, htop, less)
  cannot be reflowed at all.
- Nested splits, and simultaneous viewing of one terminal in two panes. Both
  were ruled out by the `split-viewports` spec and nothing here reopens them.
- Dragging a strip tab onto a pane to bind it. A real improvement, and a
  separate one.
