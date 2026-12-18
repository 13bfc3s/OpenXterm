use std::time::{Duration, Instant};

use openxterm::controllers::resize_settle::{ResizeSettle, WIDTH_SETTLE};

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

#[test]
fn the_first_size_a_pane_gives_is_applied_at_once() {
    let start = Instant::now();
    let mut settle = ResizeSettle::default();

    assert_eq!(settle.request((94, 32), start), Some((94, 32)));
    assert_eq!(settle.next_deadline(), None);
}

#[test]
fn asking_for_the_size_already_applied_does_nothing() {
    let start = Instant::now();
    let mut settle = ResizeSettle::default();
    settle.request((94, 32), start);

    assert_eq!(settle.request((94, 32), after(start, 5)), None);
    assert_eq!(settle.next_deadline(), None);
}

/// A height change costs nothing to apply — no line is re-wrapped — so it is
/// not worth a frame of lag.
#[test]
fn a_height_only_change_is_applied_at_once() {
    let start = Instant::now();
    let mut settle = ResizeSettle::default();
    settle.request((94, 32), start);

    assert_eq!(settle.request((94, 20), after(start, 5)), Some((94, 20)));
}

/// A width change re-wraps the whole history and sends the shell a
/// `SIGWINCH`. During a divider drag the width changes every frame, so it
/// waits until the drag pauses.
#[test]
fn a_width_change_waits_until_the_width_stops_changing() {
    let start = Instant::now();
    let mut settle = ResizeSettle::default();
    settle.request((94, 32), start);

    assert_eq!(settle.request((90, 32), after(start, 10)), None);
    assert_eq!(settle.request((85, 32), after(start, 20)), None);
    assert_eq!(settle.request((80, 32), after(start, 30)), None);
    assert_eq!(
        settle.next_deadline(),
        Some(after(start, 30) + WIDTH_SETTLE),
        "the wait restarts each time the width moves"
    );

    let settled = after(start, 30) + WIDTH_SETTLE;
    assert_eq!(settle.due(settled - Duration::from_millis(1)), None);
    assert_eq!(settle.due(settled), Some((80, 32)));
    assert_eq!(settle.next_deadline(), None);
    assert_eq!(settle.due(settled + WIDTH_SETTLE), None, "applied once");
}

#[test]
fn re_requesting_the_same_pending_width_does_not_restart_the_wait() {
    let start = Instant::now();
    let mut settle = ResizeSettle::default();
    settle.request((94, 32), start);

    settle.request((80, 32), after(start, 10));
    // An idle frame asks for the same size again.
    settle.request((80, 32), after(start, 40));

    assert_eq!(
        settle.next_deadline(),
        Some(after(start, 10) + WIDTH_SETTLE)
    );
}

/// Dragging out and straight back to where it started leaves nothing to do.
#[test]
fn returning_to_the_applied_width_cancels_the_pending_change() {
    let start = Instant::now();
    let mut settle = ResizeSettle::default();
    settle.request((94, 32), start);

    settle.request((80, 32), after(start, 10));
    assert_eq!(settle.request((94, 32), after(start, 20)), None);

    assert_eq!(settle.next_deadline(), None);
    assert_eq!(settle.due(after(start, 500)), None);
}

/// While the width is waiting, the height still follows immediately — but the
/// applied size keeps the old width, or the reflow would happen anyway.
#[test]
fn a_height_change_during_a_pending_width_change_keeps_the_old_width() {
    let start = Instant::now();
    let mut settle = ResizeSettle::default();
    settle.request((94, 32), start);

    assert_eq!(settle.request((80, 20), after(start, 10)), Some((94, 20)));
    assert_eq!(
        settle.due(after(start, 10) + WIDTH_SETTLE),
        Some((80, 20)),
        "the width lands once it settles, with the latest height"
    );
}
