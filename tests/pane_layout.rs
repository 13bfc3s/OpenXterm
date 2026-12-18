//! Index and size arithmetic for the tab strip and its split panes.
//!
//! Every insert, remove and move has to remap the tab's pane-indexed vectors
//! and the shell's transient index fields together. These are the rules those
//! call sites apply.

use openxterm::controllers::pane_layout::{
    dragged_split_fractions, equal_split_fractions, next_terminal_pane_index, next_workspace_view,
    other_tab_indices_descending, pane_maximize_active, pane_takes_focus,
    previous_terminal_pane_index, previous_workspace_view, remapped_index_after_insert,
    remapped_index_after_remove, remapped_pane_owner_after_remove, remapped_tab_index_after_move,
    seen_output_after_pane_remove, split_fractions_after_insert, split_fractions_after_remove,
    tab_move_target, MIN_PANE_FRACTION,
};
use openxterm::controllers::split_layout::{can_add_pane, MAX_SPLIT_PANES};
use openxterm::native_window::{tab_indicator, TabIndicator};

fn assert_fractions_eq(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() < 1e-5, "{actual:?} vs {expected:?}");
    }
}

#[test]
fn split_fractions_halves_the_focused_pane_on_insert() {
    assert_fractions_eq(&equal_split_fractions(3), &[1.0 / 3.0; 3]);
    assert_fractions_eq(&split_fractions_after_insert(&[1.0], 0), &[0.5, 0.5]);
    // A customized layout splits the focused first pane in place.
    assert_fractions_eq(
        &split_fractions_after_insert(&[0.7, 0.3], 0),
        &[0.35, 0.35, 0.3],
    );
    assert_fractions_eq(&split_fractions_after_insert(&[], 0), &[1.0]);
}

#[test]
fn repeated_splits_climb_to_the_stated_maximum() {
    // The cap used to fall out of MIN_PANE_FRACTION: a tenth of the axis each
    // meant ten panes and no more. It is a stated number now, so the count
    // keeps climbing and the shares rebalance under it.
    let mut fractions = vec![1.0];
    while can_add_pane(fractions.len()) {
        let focused = fractions.len() - 1;
        let before = fractions.len();
        fractions = split_fractions_after_insert(&fractions, focused);
        assert_eq!(fractions.len(), before + 1, "a split must add exactly one");
        let total: f32 = fractions.iter().sum();
        assert!(
            (total - 1.0).abs() < 1e-4,
            "{fractions:?} summed to {total}"
        );
    }
    assert_eq!(fractions.len(), MAX_SPLIT_PANES);

    let focused = fractions.len() - 1;
    assert_fractions_eq(
        &split_fractions_after_insert(&fractions, focused),
        &fractions,
    );
}

#[test]
fn halving_stops_at_the_drag_minimum_and_rebalances_instead() {
    // Below the drag minimum, halving the focused pane would hand out a
    // sliver. Spreading evenly is what lets the count keep going where the old
    // rule refused.
    assert_fractions_eq(&split_fractions_after_insert(&[1.0], 0), &[0.5, 0.5]);
    let sliver = MIN_PANE_FRACTION * 1.5;
    let rest = 1.0 - sliver;
    let rebalanced = split_fractions_after_insert(&[sliver, rest], 0);
    assert_fractions_eq(&rebalanced, &equal_split_fractions(3));
}

#[test]
fn split_fractions_redistribute_proportionally_when_a_pane_closes() {
    assert_fractions_eq(
        &split_fractions_after_remove(&[0.5, 0.25, 0.25], 0),
        &[0.5, 0.5],
    );
    assert_fractions_eq(
        &split_fractions_after_remove(&[0.2, 0.2, 0.6], 2),
        &[0.5, 0.5],
    );
    // An out-of-range index still renormalizes defensively.
    assert_fractions_eq(&split_fractions_after_remove(&[0.5, 0.5], 9), &[0.5, 0.5]);
}

#[test]
fn dragging_a_divider_moves_only_its_two_neighbors() {
    assert_fractions_eq(
        &dragged_split_fractions(&[0.5, 0.25, 0.25], 1, 0.1),
        &[0.5, 0.35, 0.15],
    );
    // Neither neighbor may shrink below the minimum share.
    assert_fractions_eq(&dragged_split_fractions(&[0.5, 0.5], 0, 0.9), &[0.9, 0.1]);
    assert_fractions_eq(&dragged_split_fractions(&[0.5, 0.5], 0, -0.9), &[0.1, 0.9]);
    // A divider index without a right-hand neighbor is ignored.
    assert_fractions_eq(&dragged_split_fractions(&[0.5, 0.5], 1, 0.2), &[0.5, 0.5]);
    // The pair's total share is preserved.
    let dragged = dragged_split_fractions(&[0.4, 0.4, 0.2], 0, 0.25);
    assert!((dragged.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    assert_fractions_eq(&dragged, &[0.65, 0.15, 0.2]);
}

#[test]
fn next_terminal_pane_wraps_to_the_first_pane() {
    assert_eq!(next_terminal_pane_index(2, 3), Some(0));
}

#[test]
fn previous_terminal_pane_wraps_to_the_last_pane() {
    assert_eq!(previous_terminal_pane_index(0, 3), Some(2));
}

#[test]
fn pane_maximize_needs_more_than_one_pane() {
    assert!(pane_maximize_active(true, 2));
    assert!(pane_maximize_active(true, 3));
    // A lone pane already fills the tab; the flag is inert.
    assert!(!pane_maximize_active(true, 1));
    assert!(!pane_maximize_active(false, 3));
}

#[test]
fn inserted_panes_keep_transient_indices_attached_to_the_same_pane() {
    assert_eq!(remapped_index_after_insert(0, 1), 0);
    assert_eq!(remapped_index_after_insert(1, 1), 2);
    assert_eq!(remapped_index_after_insert(2, 1), 3);
}

#[test]
fn pane_close_remaps_or_invalidates_mouse_press_ownership() {
    assert_eq!(remapped_pane_owner_after_remove((2, 1), 2, 1), None);
    assert_eq!(remapped_pane_owner_after_remove((2, 3), 2, 1), Some((2, 2)));
    assert_eq!(remapped_pane_owner_after_remove((1, 3), 2, 1), Some((1, 3)));
}

#[test]
fn removed_tabs_remap_or_invalidate_transient_indices() {
    assert_eq!(remapped_index_after_remove(0, 1), Some(0));
    assert_eq!(remapped_index_after_remove(1, 1), None);
    assert_eq!(remapped_index_after_remove(2, 1), Some(1));
}

#[test]
fn stored_tab_indices_follow_a_drag_reorder() {
    // Tab 0 dragged to position 2: it lands on 2, the between tabs
    // shift left, everything else stays.
    assert_eq!(remapped_tab_index_after_move(0, 0, 2), 2);
    assert_eq!(remapped_tab_index_after_move(1, 0, 2), 0);
    assert_eq!(remapped_tab_index_after_move(2, 0, 2), 1);
    assert_eq!(remapped_tab_index_after_move(3, 0, 2), 3);
    // Tab 2 dragged back to position 0: the between tabs shift right.
    assert_eq!(remapped_tab_index_after_move(2, 2, 0), 0);
    assert_eq!(remapped_tab_index_after_move(0, 2, 0), 1);
    assert_eq!(remapped_tab_index_after_move(1, 2, 0), 2);
    assert_eq!(remapped_tab_index_after_move(3, 2, 0), 3);
    // A no-op move remaps nothing.
    assert_eq!(remapped_tab_index_after_move(1, 1, 1), 1);
}

#[test]
fn tab_moves_clamp_at_the_strip_ends() {
    assert_eq!(tab_move_target(1, true, 3), Some(0));
    assert_eq!(tab_move_target(1, false, 3), Some(2));
    // No wrap at either end.
    assert_eq!(tab_move_target(0, true, 3), None);
    assert_eq!(tab_move_target(2, false, 3), None);
    // Out-of-range indices are ignored.
    assert_eq!(tab_move_target(5, true, 3), None);
    assert_eq!(tab_move_target(0, false, 0), None);
}

#[test]
fn close_other_tabs_visits_indices_descending_and_skips_the_kept_tab() {
    assert_eq!(other_tab_indices_descending(1, 4), vec![3, 2, 0]);
    assert_eq!(other_tab_indices_descending(0, 3), vec![2, 1]);
    assert_eq!(other_tab_indices_descending(2, 3), vec![1, 0]);
    assert!(other_tab_indices_descending(0, 1).is_empty());
    assert!(other_tab_indices_descending(0, 0).is_empty());
}

#[test]
fn pane_close_removes_its_generation_from_the_activity_baseline() {
    let baseline = seen_output_after_pane_remove(150, 100);
    assert_eq!(baseline, 50);
    assert_eq!(
        tab_indicator(false, 51 > baseline, false),
        TabIndicator::Activity
    );
    assert_eq!(seen_output_after_pane_remove(20, 30), 0);
}

#[test]
fn cycling_views_passes_through_home_in_both_directions() {
    // Home is part of the cycle, not just its start. A terminal takes Tab for
    // the shell, so the keyboard needs a route back to a screen where Tab
    // moves focus; without Home in the ring there is none.
    assert_eq!(next_workspace_view(None, 3), Some(0));
    assert_eq!(next_workspace_view(Some(0), 3), Some(1));
    assert_eq!(
        next_workspace_view(Some(2), 3),
        None,
        "last tab wraps to Home"
    );

    assert_eq!(previous_workspace_view(None, 3), Some(2), "Home wraps back");
    assert_eq!(previous_workspace_view(Some(2), 3), Some(1));
    assert_eq!(previous_workspace_view(Some(0), 3), None);
}

#[test]
fn cycling_with_no_terminal_tabs_stays_on_home() {
    assert_eq!(next_workspace_view(None, 0), None);
    assert_eq!(previous_workspace_view(None, 0), None);
}

#[test]
fn cycling_a_single_tab_alternates_with_home() {
    assert_eq!(next_workspace_view(None, 1), Some(0));
    assert_eq!(next_workspace_view(Some(0), 1), None);
    assert_eq!(previous_workspace_view(Some(0), 1), None);
    assert_eq!(previous_workspace_view(None, 1), Some(0));
}

/// Closing the tab being looked at shows the one that took its place, or the
/// one before it when it was last, never Home while tabs remain.
#[test]
fn closing_the_active_tab_shows_its_neighbour() {
    use openxterm::controllers::pane_layout::active_tab_after_close;

    // Three tabs, the middle one closed: the old third is now second.
    assert_eq!(active_tab_after_close(Some(1), 1, 2), Some(1));
    // The last one closed: the one before it.
    assert_eq!(active_tab_after_close(Some(2), 2, 2), Some(1));
    // The only one closed: Home.
    assert_eq!(active_tab_after_close(Some(0), 0, 0), None);
}

#[test]
fn closing_another_tab_keeps_the_one_being_looked_at() {
    use openxterm::controllers::pane_layout::active_tab_after_close;

    assert_eq!(active_tab_after_close(Some(2), 0, 2), Some(1));
    assert_eq!(active_tab_after_close(Some(0), 2, 2), Some(0));
    assert_eq!(active_tab_after_close(None, 1, 2), None, "Home stays Home");
}

#[test]
fn a_terminal_opened_from_the_keyboard_fills_the_focused_blank_pane() {
    use openxterm::controllers::pane_layout::blank_pane_to_fill;
    // A fresh split: both panes blank, the first focused.
    assert_eq!(blank_pane_to_fill(true, 0, &[false, false]), Some(0));
    assert_eq!(blank_pane_to_fill(true, 1, &[true, false]), Some(1));
    // The focused pane already shows something: a new tab, as before.
    assert_eq!(blank_pane_to_fill(true, 0, &[true, false]), None);
    // Not a split.
    assert_eq!(blank_pane_to_fill(false, 0, &[false]), None);
    // A stale index names no pane.
    assert_eq!(blank_pane_to_fill(true, 5, &[false, false]), None);
}

#[test]
fn a_mouse_paste_focuses_the_pane_it_lands_in() {
    assert!(
        pane_takes_focus(true, false),
        "a press of any button focuses, including a right click a program reading the mouse takes"
    );
    assert!(
        pane_takes_focus(false, true),
        "a middle/right-click paste focuses"
    );
    assert!(
        !pane_takes_focus(false, false),
        "nothing happened: focus stays put"
    );
}
