//! Index and size arithmetic for the terminal tab strip and its split panes.
//!
//! A terminal tab keeps several vectors indexed by pane — the panes
//! themselves, their kinds, their origins, their split fractions — plus
//! transient fields elsewhere in the shell that hold a pane or tab index.
//! Every insert, remove and move has to remap all of them consistently. An
//! edit that updates some of the sites and not others compiles, draws, and is
//! silently wrong, because the draw path rebuilds a mismatched fractions
//! vector rather than failing.
//!
//! Keeping the arithmetic here, tested on its own, is what makes that class of
//! edit reviewable: the rule lives in one place and the call sites only have to
//! apply it.

/// Whether a tab's maximize toggle is in effect: maximizing is only
/// meaningful while the tab actually has more than one pane.
use crate::controllers::split_layout::can_add_pane;

pub fn pane_maximize_active(maximized: bool, pane_count: usize) -> bool {
    maximized && pane_count > 1
}

/// The indices to close for "close other tabs", highest first so each
/// close leaves the remaining indices (including the kept tab's shifting
/// position) valid.
pub fn other_tab_indices_descending(keep: usize, tab_count: usize) -> Vec<usize> {
    (0..tab_count)
        .rev()
        .filter(|index| *index != keep)
        .collect()
}

/// Keep an index attached to the same item when a new item is inserted.
pub const fn remapped_index_after_insert(index: usize, inserted: usize) -> usize {
    if index >= inserted {
        index + 1
    } else {
        index
    }
}

/// Keep an index attached to the same item when another item is removed;
/// `None` means the indexed item itself was removed.
pub const fn remapped_index_after_remove(index: usize, removed: usize) -> Option<usize> {
    if index == removed {
        None
    } else if index > removed {
        Some(index - 1)
    } else {
        Some(index)
    }
}

/// Keep a `(tab, pane)` owner attached to the same pane when one pane is
/// removed from a specific tab. Removing the owner invalidates it.
pub const fn remapped_pane_owner_after_remove(
    owner: (usize, usize),
    tab: usize,
    removed: usize,
) -> Option<(usize, usize)> {
    if owner.0 != tab {
        Some(owner)
    } else {
        match remapped_index_after_remove(owner.1, removed) {
            Some(pane) => Some((owner.0, pane)),
            None => None,
        }
    }
}

/// Where a stored tab index points after the tab at `from` moves to
/// position `to` (remove + insert): the moved tab lands on `to`, and the
/// tabs between them shift one place toward `from`.
pub fn remapped_tab_index_after_move(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < to && index > from && index <= to {
        index - 1
    } else if to < from && index >= to && index < from {
        index + 1
    } else {
        index
    }
}

/// The neighbor position a tab moves to, or `None` when it is already at
/// that end of the strip (moves clamp; they do not wrap).
pub fn tab_move_target(index: usize, left: bool, tab_count: usize) -> Option<usize> {
    if index >= tab_count {
        return None;
    }
    if left {
        index.checked_sub(1)
    } else {
        (index + 1 < tab_count).then_some(index + 1)
    }
}

/// Adjust an aggregate activity baseline when a pane leaves the tab. The
/// removed pane's monotonic counter must leave the baseline too, otherwise
/// output from surviving panes can be hidden behind a total they can no longer
/// reach.
pub const fn seen_output_after_pane_remove(seen: u64, removed_generation: u64) -> u64 {
    seen.saturating_sub(removed_generation)
}

/// The view after `active`, cycling Home and the terminal tabs together.
///
/// `None` is Home. Home is part of the cycle rather than a place you can only
/// leave, which matters for more than symmetry: a terminal owns the keyboard,
/// so Tab inside one belongs to the shell. Without a keyboard route back to a
/// screen where Tab moves focus, a user working entirely from the keyboard
/// could reach a terminal and then have no way out.
pub fn next_workspace_view(active: Option<usize>, tab_count: usize) -> Option<usize> {
    match active {
        // Home to the first tab, or stay on Home when there are none.
        None => (tab_count > 0).then_some(0),
        // The last tab wraps to Home, not to the first tab.
        Some(index) if index + 1 >= tab_count => None,
        Some(index) => Some(index + 1),
    }
}

/// The view before `active`, cycling Home and the terminal tabs together.
pub fn previous_workspace_view(active: Option<usize>, tab_count: usize) -> Option<usize> {
    match active {
        // Home wraps backwards to the last tab.
        None => tab_count.checked_sub(1),
        Some(0) => None,
        Some(index) => Some(index - 1),
    }
}

/// The tab to show after the user closes tab `closed`, given which was
/// showing (`None` is Home) and how many tabs are left.
///
/// Closing the tab you are looking at moves to its neighbour, the one that
/// slid into its place or, when it was last, the one before it, as a browser
/// does. Falling back to Home made every close a trip back
/// through the tab strip. Home is only where you land when nothing is left.
pub fn active_tab_after_close(
    active: Option<usize>,
    closed: usize,
    remaining: usize,
) -> Option<usize> {
    match active {
        Some(index) if index == closed => remaining.checked_sub(1).map(|last| closed.min(last)),
        Some(index) => remapped_index_after_remove(index, closed),
        None => None,
    }
}

/// Whether a split pane becomes the focused one this frame: a press of any
/// mouse button inside it, or a mouse paste (middle or right click) delivered
/// to it. The paste lands in the pane under the pointer, so leaving focus on
/// another pane would send the next keystroke somewhere the user was not
/// looking.
///
/// Any button, not just the left one: a program that reads the mouse (Claude
/// Code, vim, htop) takes the right and middle clicks itself and pastes on
/// its own, so no paste reaches this side to say where focus should go.
pub fn pane_takes_focus(press_inside: bool, received_mouse_paste: bool) -> bool {
    press_inside || received_mouse_paste
}

/// Return the pane after `active_index`, wrapping at the end.
pub fn next_terminal_pane_index(active_index: usize, pane_count: usize) -> Option<usize> {
    (pane_count > 0).then(|| (active_index.min(pane_count - 1) + 1) % pane_count)
}

/// Return the pane before `active_index`, wrapping at the start.
pub fn previous_terminal_pane_index(active_index: usize, pane_count: usize) -> Option<usize> {
    (pane_count > 0).then(|| {
        active_index
            .min(pane_count - 1)
            .checked_sub(1)
            .unwrap_or(pane_count - 1)
    })
}

/// Smallest share of the split axis a pane may be *dragged* down to.
///
/// Only dragging. It used to double as the cap on how many panes a tab could
/// have — one tenth of the axis each meant ten panes and a user-visible error
/// on the eleventh split — and that reading is gone: the maximum is
/// [`crate::controllers::split_layout::MAX_SPLIT_PANES`], stated outright,
/// because a grid's cells are not fractions of any single axis and could never
/// have been bounded this way.
pub const MIN_PANE_FRACTION: f32 = 0.1;

/// Equal shares for `pane_count` panes along the split axis.
pub fn equal_split_fractions(pane_count: usize) -> Vec<f32> {
    let pane_count = pane_count.max(1);
    vec![1.0 / pane_count as f32; pane_count]
}

/// Shares after a new pane is inserted beside the focused pane. The focused
/// pane gives half its share to the newcomer; layouts are rebalanced evenly
/// when halving would cross the minimum pane size.
pub fn split_fractions_after_insert(fractions: &[f32], focused: usize) -> Vec<f32> {
    if fractions.is_empty() {
        return vec![1.0];
    }
    if !can_add_pane(fractions.len()) {
        return fractions.to_vec();
    }
    let focused = focused.min(fractions.len() - 1);
    let half = fractions[focused] / 2.0;
    // Past roughly ten panes an even share is already below the drag minimum,
    // so halving the focused pane would hand out a sliver. Rebalancing instead
    // is what lets the count keep climbing to the stated maximum: the minimum
    // now redistributes rather than refuses.
    if half < MIN_PANE_FRACTION {
        return equal_split_fractions(fractions.len() + 1);
    }
    let mut fractions = fractions.to_vec();
    fractions[focused] = half;
    fractions.insert(focused + 1, half);
    fractions
}

/// Shares after the pane at `removed` closes: its share is redistributed
/// proportionally so the remaining panes keep their relative sizes.
pub fn split_fractions_after_remove(fractions: &[f32], removed: usize) -> Vec<f32> {
    let mut fractions = fractions.to_vec();
    if removed < fractions.len() {
        fractions.remove(removed);
    }
    let total: f32 = fractions.iter().sum();
    if total <= 0.0 {
        return equal_split_fractions(fractions.len().max(1));
    }
    for fraction in &mut fractions {
        *fraction /= total;
    }
    fractions
}

/// Shares after the divider between panes `divider` and `divider + 1`
/// moves by `delta` (a fraction of the split axis). Only the two
/// neighboring panes change, and neither may shrink below
/// [`MIN_PANE_FRACTION`] (or half the pair when the pair is already
/// smaller than two minimums).
pub fn dragged_split_fractions(fractions: &[f32], divider: usize, delta: f32) -> Vec<f32> {
    let mut fractions = fractions.to_vec();
    if !delta.is_finite() || divider + 1 >= fractions.len() {
        return fractions;
    }
    let pair = fractions[divider] + fractions[divider + 1];
    let min = MIN_PANE_FRACTION.min(pair / 2.0);
    let first = (fractions[divider] + delta).clamp(min, pair - min);
    fractions[divider] = first;
    fractions[divider + 1] = pair - first;
    fractions
}

/// The pane a terminal opened from the keyboard should fill: the focused
/// pane of a split tab, while it is blank. `None` opens a tab as usual.
///
/// A split tab arrives as blank panes filled from each pane's menu, and that
/// menu sits in the pane's own tab, out of Tab's reach; Ctrl+Shift+T, quick
/// connect, the sessions list and the palette all opened a new tab beside the
/// split instead, so a split could not be filled from the keyboard (found in
/// the keyboard-only pass of #150). `bound` says which panes show a terminal.
pub fn blank_pane_to_fill(is_split: bool, active_pane: usize, bound: &[bool]) -> Option<usize> {
    (is_split && bound.get(active_pane) == Some(&false)).then_some(active_pane)
}
