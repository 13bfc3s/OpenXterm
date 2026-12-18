//! Long selections: Shift+click extends, and a drag past the edge scrolls.

use openxterm::controllers::terminal_selection::{
    autoscroll_offset, autoscroll_speed, autoscroll_step, press_action, PressAction,
    AUTOSCROLL_SPEED, MAX_AUTOSCROLL_SPEED,
};

#[test]
fn shift_click_extends_a_selection_in_the_same_pane() {
    assert_eq!(press_action(true, true), PressAction::Extend);
    // No selection here to extend: start one.
    assert_eq!(press_action(true, false), PressAction::Start);
    assert_eq!(press_action(false, true), PressAction::Start);
    assert_eq!(press_action(false, false), PressAction::Start);
}

#[test]
fn dragging_past_an_edge_scrolls_faster_the_further_out() {
    let (top, bottom, line) = (100.0, 500.0, 20.0);
    assert_eq!(autoscroll_speed(300.0, top, bottom, line), 0.0);
    assert_eq!(autoscroll_speed(100.0, top, bottom, line), 0.0);
    assert_eq!(
        autoscroll_speed(100.0 - 0.001, top, bottom, line).round(),
        -AUTOSCROLL_SPEED
    );
    assert_eq!(
        autoscroll_speed(520.0, top, bottom, line),
        2.0 * AUTOSCROLL_SPEED
    );
    assert_eq!(
        autoscroll_speed(-5000.0, top, bottom, line),
        -MAX_AUTOSCROLL_SPEED
    );
    assert_eq!(
        autoscroll_speed(5000.0, top, bottom, line),
        MAX_AUTOSCROLL_SPEED
    );
}

#[test]
fn edge_scrolling_goes_by_time_not_by_frame() {
    // 12 lines a second at 60 frames a second: a line every five frames.
    let (mut carry, mut moved) = (0.0, 0);
    for _ in 0..60 {
        let (lines, rest) = autoscroll_step(-12.0, 1.0 / 60.0, carry);
        moved += lines;
        carry = rest;
    }
    assert!((-12..=-11).contains(&moved), "{moved}");
    // Coming back inside, or turning round, drops what was carried.
    assert_eq!(autoscroll_step(0.0, 0.016, -0.9), (0, 0.0));
    assert_eq!(autoscroll_step(12.0, 0.016, -0.9), (0, 0.0));
    // A stalled frame does not jump the view.
    assert_eq!(autoscroll_step(240.0, 5.0, 0.0).0, 24);
}

#[test]
fn edge_scrolling_stays_within_the_scrollback() {
    assert_eq!(autoscroll_offset(100.0, -2, 20.0, 1000.0), 60.0);
    assert_eq!(autoscroll_offset(10.0, -3, 20.0, 1000.0), 0.0);
    assert_eq!(autoscroll_offset(990.0, 3, 20.0, 1000.0), 1000.0);
}

#[test]
fn eviction_moves_both_ends_up_by_the_lines_dropped() {
    use openxterm::controllers::terminal_selection::shift_for_eviction;
    assert_eq!(
        shift_for_eviction((10, 2), (12, 5), 3, 7),
        Some(((6, 2), (8, 5)))
    );
    assert_eq!(
        shift_for_eviction((10, 2), (12, 5), 7, 7),
        Some(((10, 2), (12, 5)))
    );
}

#[test]
fn a_selection_whose_start_scrolled_away_is_dropped() {
    use openxterm::controllers::terminal_selection::shift_for_eviction;
    assert_eq!(shift_for_eviction((1, 0), (12, 5), 0, 2), None);
    assert_eq!(shift_for_eviction((12, 0), (1, 5), 0, 2), None);
}
