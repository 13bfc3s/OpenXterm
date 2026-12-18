//! Scrollback search: where a query matches, in cell columns, and which
//! match is current.
//!
//! Matching is case-insensitive and per line. Columns are cells, not
//! characters, so a match after a wide character (CJK, emoji) highlights the
//! cells it is drawn in: a wide character's continuation cell belongs to the
//! character before it.

use crate::term_screen::Cell;

/// One match: line index into the pane's lines, and the half-open range of
/// cell columns it covers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SearchMatch {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

/// Every non-overlapping match of `query` in `lines`, top to bottom and left
/// to right. `first_line` is the index of `lines[0]`. An empty query matches
/// nothing.
pub fn find_matches(lines: &[Vec<Cell>], first_line: usize, query: &str) -> Vec<SearchMatch> {
    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut matches = Vec::new();
    for (offset, line) in lines.iter().enumerate() {
        // The line's lowercase text, and for each cell the byte where its
        // text starts, so a byte range maps back to cells.
        let mut text = String::new();
        let mut starts: Vec<(usize, usize)> = Vec::new();
        for (column, cell) in line.iter().enumerate() {
            if cell.is_wide_continuation() {
                continue;
            }
            starts.push((text.len(), column));
            text.extend(cell.glyph().flat_map(char::to_lowercase));
        }
        let column_at = |byte: usize| -> usize {
            match starts.binary_search_by_key(&byte, |(start, _)| *start) {
                Ok(at) => starts[at].1,
                Err(at) => starts[at.saturating_sub(1)].1,
            }
        };
        // The cell after the one holding the match's last byte, which is
        // past a wide character's continuation cell too.
        let column_after = |byte: usize| -> usize {
            match starts.iter().find(|(start, _)| *start >= byte) {
                Some((_, column)) => *column,
                None => line.len(),
            }
        };
        for (byte, found) in text.match_indices(&needle) {
            matches.push(SearchMatch {
                line: first_line + offset,
                start: column_at(byte),
                end: column_after(byte + found.len()),
            });
        }
    }
    matches
}

/// The match to show first for a new query: the last one, nearest the prompt,
/// as searching back through output starts from where you are.
pub fn initial(count: usize) -> usize {
    count.saturating_sub(1)
}

/// The match after `current` (`forward`, towards newer output) or before it,
/// wrapping at either end.
pub fn step(current: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        return 0;
    }
    let current = current.min(count - 1);
    if forward {
        (current + 1) % count
    } else {
        (current + count - 1) % count
    }
}

/// "3 of 12", or "No matches".
pub fn position_label(current: usize, count: usize) -> String {
    if count == 0 {
        "No matches".to_string()
    } else {
        format!("{} of {count}", current.min(count - 1) + 1)
    }
}
