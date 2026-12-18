//! Which of a terminal's lines its pane shows and scrolls over.

use std::ops::Range;

/// The lines a pane scrolls over, as indexes into scrollback followed by the
/// screen: all of them normally, so history is a scroll away, but only the
/// screen while a full-screen program has the alternate screen.
///
/// A full-screen program's screen has no history: vim, less, htop and mc
/// draw every row of it. Scrolling over the primary screen's history there
/// put that history beside the program's own screen. Seen live: whenever the
/// pane was a fraction of a row taller than the grid, the last line `git
/// log` had left in scrollback sat above mc's menu bar, and mc looked one row
/// out of place.
pub fn scrollable_lines(total_lines: usize, grid_rows: usize, alternate: bool) -> Range<usize> {
    if alternate {
        total_lines.saturating_sub(grid_rows)..total_lines
    } else {
        0..total_lines
    }
}

/// How many rows a pane's terminal gets: every whole line that fits in
/// `available_height`, between 5 and 200.
///
/// It used to be one fewer, from the first version of the embedded terminal,
/// with no reason recorded and nothing drawn in the row it kept free. The
/// spare row showed whatever came before the screen: after `clear` the old
/// output's last line still sat above the prompt, and a full-screen program
/// looked one row out of place.
pub fn grid_rows(available_height: f32, line_height: f32) -> usize {
    ((available_height / line_height.max(1.0)) as usize).clamp(5, 200)
}

/// The grid column under `x` in a row starting at `left`, clamped to the
/// grid. `cell_width` must be the advance as drawn (`terminal_cell_width`),
/// not a raw glyph width: measured unrounded, the mapping ran ahead of the
/// text and selections began a cell or two left of the click (ticket 21).
/// Both selection and mouse reporting map the pointer through this.
pub fn column_at(x: f32, left: f32, cell_width: f32, grid_cols: usize) -> usize {
    (((x - left).max(0.0) / cell_width.max(1.0)) as usize).min(grid_cols.saturating_sub(1))
}
