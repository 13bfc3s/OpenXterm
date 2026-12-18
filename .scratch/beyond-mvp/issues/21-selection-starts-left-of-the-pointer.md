# Terminal selection starts left of the pointer

Status: resolved

Priority: P1 · Effort: M · Found by manual validation, 2026-08-25

Standing: Still open, re-checked 2026-09-10: `glyph_width(&font, 'm')` remains at `src/native_window.rs:8929` and the column calculation has not been extracted.

## Problem

Dragging a selection in a terminal pane begins a few characters to the left of
where the pointer actually is. Reported from a real session while validating
Phases 1–3.

**Not a regression from the mouse-motion work.** `git blame` puts both relevant
lines in `b60dff3` (2026-07-20, "keep scaled workspace controls accessible"),
about a month earlier, and the motion reporting added in ticket `05` is gated on
`mouse_mode != MouseMode::Off` (`src/native_window.rs:9448`) — so in a plain
shell, where an application has not grabbed the mouse, none of that code runs.

## Likely cause

The grid's cell width is measured from a single glyph:

```rust
let char_width = ui.fonts(|fonts| fonts.glyph_width(&font, 'm'));
```

`src/native_window.rs:8913`. Every hit test then divides by it:

```rust
let col = (((pos.x - rect.left()).max(0.0) / char_width.max(1.0)) as usize)
```

`src/native_window.rs:9221` for selection, and the same shape at `:9493` for
mouse reporting.

If `glyph_width('m')` is even slightly wider than the advance the renderer
actually uses when laying out a row, the computed column comes out too small,
and the error accumulates with distance from the left edge — which is exactly
the reported symptom. `'m'` is the widest glyph in many faces; in a strictly
monospaced font its advance equals every other, but the fallback stack
(`terminal_fonts.rs`, the bundled symbol font) means the row is not necessarily
laid out at that advance.

## What to do

- Measure the cell width the same way the renderer lays a row out, rather than
  from one glyph. `src/term_render.rs` builds the `LayoutJob`; whatever advance
  it produces is the number the hit test needs.
- Assert the round trip: for a pane of known width, the column under the centre
  of cell *n* must come back as *n*, for every *n* across the row. That is a
  pure function of `char_width`, `rect.left()` and `pos.x`, so it can be tested
  without a window once the calculation is extracted.
- Check the same fix lands on the mouse-reporting path at `:9493`, which shares
  the formula and would otherwise report the wrong cell to vim and tmux.

## Note

Worth extracting the column calculation into a named function while fixing it.
Two copies of the same arithmetic drifting apart is how one of them ends up
wrong in a way nobody notices.

## Resolution

2026-12-17. The drift itself was fixed in `5a39c0d` (2026-10-23): the cell
width is the advance as egui draws it (`terminal_cell_width`), and fallback
glyphs stay on the grid (`term_render::line_layout_on_grid`). The ticket's
last step is now done too: the column calculation is
`controllers::pane_view::column_at`, used by both selection and mouse
reporting, with a round-trip test for every cell across a 120-column row in
`tests/pane_view.rs`.
