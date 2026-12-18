use openxterm::controllers::pane_view::scrollable_lines;

#[test]
fn a_shell_scrolls_over_its_whole_history() {
    assert_eq!(scrollable_lines(2035, 35, false), 0..2035);
    assert_eq!(scrollable_lines(10, 35, false), 0..10);
}

/// Seen live: mc drawn one row low under the last line git log left in
/// scrollback. A full-screen program's view is its screen and nothing else.
#[test]
fn a_full_screen_program_shows_only_its_screen() {
    assert_eq!(scrollable_lines(2035, 35, true), 2000..2035);
    // No history yet: the screen is all there is.
    assert_eq!(scrollable_lines(35, 35, true), 0..35);
    assert_eq!(scrollable_lines(10, 35, true), 0..10);
}

/// Every whole line that fits: a spare row showed the line before the
/// screen above it (after `clear`, above mc's menu bar).
#[test]
fn the_grid_takes_every_whole_row_that_fits() {
    use openxterm::controllers::pane_view::grid_rows;
    assert_eq!(grid_rows(598.0, 17.0), 35);
    assert_eq!(grid_rows(612.0, 17.0), 36);
    assert_eq!(grid_rows(611.9, 17.0), 35);
    // Bounds: never so few a shell is unusable, never absurdly many.
    assert_eq!(grid_rows(10.0, 17.0), 5);
    assert_eq!(grid_rows(100_000.0, 17.0), 200);
    assert_eq!(grid_rows(100.0, 0.0), 100);
}

#[test]
fn the_column_under_the_centre_of_each_cell_is_that_cell() {
    use openxterm::controllers::pane_view::column_at;
    // 8 px cells (an 8.43 px glyph as egui draws it) starting at x = 13.
    for n in 0..120 {
        let centre = 13.0 + (n as f32 + 0.5) * 8.0;
        assert_eq!(column_at(centre, 13.0, 8.0, 120), n, "cell {n}");
    }
}

#[test]
fn a_column_is_clamped_to_the_grid() {
    use openxterm::controllers::pane_view::column_at;
    assert_eq!(column_at(5.0, 13.0, 8.0, 80), 0);
    assert_eq!(column_at(10_000.0, 13.0, 8.0, 80), 79);
    assert_eq!(column_at(20.0, 13.0, 0.0, 80), 7);
    assert_eq!(column_at(20.0, 13.0, 8.0, 0), 0);
}
