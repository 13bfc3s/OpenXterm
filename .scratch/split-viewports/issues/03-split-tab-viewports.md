# A split tab whose panes view terminals, with a picker and a per-pane X

Status: resolved

Effort: L · Blocked by: 01, 02

## Why

`TabView` (`6203`) has no variant for a tab that owns no terminal, and
`render_terminal_pane` has no path for a pane bound to nothing.

## What

- `TabEntry::Split(SplitTab)` alongside `TabEntry::Terminal(TerminalId)`.
- Split creates one of these instead of spawning a shell — `split_terminal_tab`
  (`8051`) stops calling `EmbeddedTerminal::spawn`.
- Each pane gets a footer with a terminal picker listing every terminal
  currently in the strip, plus "Blank".
- The per-pane tab (added recently at `8348`) gains an `X` that unbinds.
- A blank pane draws as an empty themed rect with its picker.

## The invariant

A terminal is either one `TabEntry::Terminal` or one `Pane.bound` — never both,
never neither. Binding removes it from the strip; `X` returns it. Assert this in
a controller test, not in the renderer.

## Watch out

`tab_label()` (`2957`) indexes `panes[active_pane_index()]` and panics on an
empty pane list. A split tab needs its own label.

## Done, 2026-09-12

Shipped in three steps: blank-capable panes, Split opening a layout, then the
picker and the X.

**Closing a split tab releases its terminals rather than killing them.** The
spec did not say, and it is the one judgement call here. Everything in a split
tab's panes was bound from the strip; dismissing a layout is not a request to
end the sessions arranged in it, so they come back as tabs. A session tab still
kills what nothing else shows, exactly as before. If that is wrong, it is one
branch in `close_terminal_tab`.

**Two bugs the screen caught that nothing else would have.**

A blank pane has to *claim* its rect, not merely paint it: the enclosing
`allocate_ui_with_layout` advances the parent by the child's `min_rect`, so a
pane that only painted advanced by the height of its own tab and let the next
pane eat the rest of the cell. With two blank panes the first got 21 pixels.

The pane tab's full-rect focus `interact` swallowed the picker. egui gives an
overlapping hit to the last-registered widget, and that rect was registered
after the frame's contents, so no click ever reached the menu. It is skipped on
a split tab, where the tab carries controls; clicking the pane body still
focuses it.

## Verified

- 53 test binaries, clippy clean.
- In the running app, counting real shells: bind a session into a pane and the
  strip tab goes away with the count unchanged; press the pane's X and it comes
  back as a tab, still unchanged. Nothing spawns, nothing dies.
- In-file tests assert the partition rule directly, including that
  `duplicated_bindings` stays empty.
