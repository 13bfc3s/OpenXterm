use openxterm::controllers::terminal_search::{
    find_matches, initial, position_label, step, SearchMatch,
};
use openxterm::term_screen::{Cell, WIDE_CONTINUATION};

/// A line of one cell per character, with `|` standing for a wide
/// character's continuation cell.
fn line(text: &str) -> Vec<Cell> {
    text.chars()
        .map(|ch| {
            let mut cell = Cell::default();
            cell.character = if ch == '|' { WIDE_CONTINUATION } else { ch };
            cell
        })
        .collect()
}

fn found(line: usize, start: usize, end: usize) -> SearchMatch {
    SearchMatch { line, start, end }
}

#[test]
fn matches_are_case_insensitive_per_line_and_non_overlapping() {
    let lines = [line("Error: disk"), line("no match"), line("error error")];
    assert_eq!(
        find_matches(&lines, 100, "ERROR"),
        [found(100, 0, 5), found(102, 0, 5), found(102, 6, 11)]
    );
    assert_eq!(
        find_matches(&[line("aaaa")], 0, "aa"),
        [found(0, 0, 2), found(0, 2, 4)]
    );
    assert!(find_matches(&lines, 0, "").is_empty());
    assert!(find_matches(&lines, 0, "absent").is_empty());
}

/// After a wide character the match is in cells, not characters, and a wide
/// character inside a match takes its continuation cell with it.
#[test]
fn columns_are_cells_so_wide_characters_line_up() {
    // 日 and 本 each take two cells.
    let lines = [line("日|本|ok 日|")];
    assert_eq!(find_matches(&lines, 0, "ok"), [found(0, 4, 6)]);
    assert_eq!(find_matches(&lines, 0, "本"), [found(0, 2, 4)]);
    assert_eq!(find_matches(&lines, 0, "k 日"), [found(0, 5, 9)]);
}

#[test]
fn the_first_match_shown_is_the_newest_and_stepping_wraps() {
    assert_eq!(initial(12), 11);
    assert_eq!(initial(0), 0);
    assert_eq!(step(11, 12, true), 0);
    assert_eq!(step(0, 12, false), 11);
    assert_eq!(step(4, 12, false), 3);
    assert_eq!(step(40, 12, true), 0, "a stale index is clamped first");
    assert_eq!(step(0, 0, true), 0);
}

#[test]
fn the_position_reads_one_based() {
    assert_eq!(position_label(2, 12), "3 of 12");
    assert_eq!(position_label(99, 12), "12 of 12");
    assert_eq!(position_label(0, 0), "No matches");
}
