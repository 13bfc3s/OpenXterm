use std::time::{Duration, Instant};

use openxterm::controllers::workspace_autosave::{
    autosave_check_due, may_overwrite, next_check_delay, AUTOSAVE_INTERVAL, WAKE_SLACK,
};

#[test]
fn the_first_check_happens_immediately() {
    // A session that ends seconds after it starts should still leave something
    // behind; waiting out a full interval before the first write would mean it
    // does not.
    assert!(autosave_check_due(None, Instant::now()));
}

#[test]
fn checks_are_spaced_by_the_interval() {
    let start = Instant::now();
    assert!(!autosave_check_due(Some(start), start));
    assert!(!autosave_check_due(
        Some(start),
        start + AUTOSAVE_INTERVAL - WAKE_SLACK - Duration::from_millis(1)
    ));
    assert!(autosave_check_due(Some(start), start + AUTOSAVE_INTERVAL));
    assert!(autosave_check_due(
        Some(start),
        start + AUTOSAVE_INTERVAL * 10
    ));
}

#[test]
fn the_window_of_loss_is_seconds_not_minutes() {
    // The point of the change is that a kill -9 costs you at most this much
    // arrangement. A long interval would technically pass every other test
    // here while giving back most of the problem.
    assert!(
        AUTOSAVE_INTERVAL <= Duration::from_secs(5),
        "an autosave that saves rarely is barely an autosave"
    );
}

#[test]
fn an_empty_layout_never_overwrites_a_restore_offer() {
    // The startup case. A restore is offered, not applied, so the live layout
    // is legitimately empty until the user clicks — and writing it then would
    // erase the workspace the offer is about.
    assert!(!may_overwrite(true, true));
}

#[test]
fn closing_every_tab_is_still_worth_saving() {
    // Once the offer is gone, an empty layout is something the user did, and
    // it should survive a restart like any other arrangement.
    assert!(may_overwrite(true, false));
}

#[test]
fn a_layout_with_tabs_is_always_worth_saving() {
    // Even with an offer still outstanding: the user has opened something, so
    // what is on screen is the real state, and it is no longer in danger of
    // being mistaken for "nothing was here".
    assert!(may_overwrite(false, true));
    assert!(may_overwrite(false, false));
}

#[test]
fn a_check_that_ran_schedules_nothing_and_lets_the_window_idle() {
    // The delay is only ever asked for when a check was skipped. Having just
    // run one, the caller does not ask at all — which is what stops the app
    // waking every couple of seconds forever on an idle desktop.
    let start = Instant::now();
    assert_eq!(next_check_delay(Some(start), start), AUTOSAVE_INTERVAL);
    assert_eq!(
        next_check_delay(Some(start), start + AUTOSAVE_INTERVAL / 2),
        AUTOSAVE_INTERVAL / 2,
        "a skipped check asks for exactly the time it has left to wait"
    );
}

#[test]
fn a_due_check_asks_for_no_delay_at_all() {
    let start = Instant::now();
    assert_eq!(next_check_delay(None, start), Duration::ZERO);
    assert_eq!(
        next_check_delay(Some(start), start + AUTOSAVE_INTERVAL * 3),
        Duration::ZERO,
        "an overdue check must not ask to wait longer still"
    );
}

/// The event loop wakes a little before the deadline it was given. A wake
/// that early is the check it asked for, not a reason to ask again a
/// fraction of a millisecond later.
#[test]
fn a_wake_slightly_before_the_deadline_counts_as_due() {
    let start = Instant::now();
    let early = start + AUTOSAVE_INTERVAL - Duration::from_millis(1);

    assert!(autosave_check_due(Some(start), early));
    assert_eq!(next_check_delay(Some(start), early), Duration::ZERO);
}

#[test]
fn a_check_well_before_the_deadline_still_waits() {
    let start = Instant::now();
    let halfway = start + AUTOSAVE_INTERVAL / 2;

    assert!(!autosave_check_due(Some(start), halfway));
    assert_eq!(
        next_check_delay(Some(start), halfway),
        AUTOSAVE_INTERVAL / 2
    );
}
