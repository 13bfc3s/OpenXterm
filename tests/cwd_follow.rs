use std::time::{Duration, Instant};

use openxterm::controllers::cwd_follow::{CwdFollow, FOLLOW_INTERVAL};

#[test]
fn a_new_directory_is_followed_and_a_repeated_one_is_not() {
    let mut follow = CwdFollow::default();
    let start = Instant::now();
    follow.report("/srv");
    assert_eq!(follow.take_due(start).as_deref(), Some("/srv"));

    // Every prompt says the same thing again; the pane stays wherever the
    // user has since browsed to.
    let later = start + FOLLOW_INTERVAL * 2;
    follow.report("/srv");
    assert_eq!(follow.take_due(later), None);

    follow.report("/srv/downloads");
    assert_eq!(follow.take_due(later).as_deref(), Some("/srv/downloads"));
    assert_eq!(follow.last_reported(), Some("/srv/downloads"));
}

#[test]
fn a_change_inside_the_interval_waits_instead_of_being_lost() {
    let mut follow = CwdFollow::default();
    let start = Instant::now();
    follow.report("/a");
    assert!(follow.take_due(start).is_some());

    follow.report("/b");
    follow.report("/c");
    let soon = start + Duration::from_millis(50);
    assert_eq!(follow.take_due(soon), None);
    assert_eq!(follow.next_deadline(), Some(start + FOLLOW_INTERVAL));
    // Only the latest directory is owed.
    assert_eq!(
        follow.take_due(start + FOLLOW_INTERVAL).as_deref(),
        Some("/c")
    );
    assert_eq!(follow.next_deadline(), None);
}

#[test]
fn reset_forgets_the_owed_move_and_can_seed_a_known_directory() {
    let mut follow = CwdFollow::default();
    follow.report("/old");
    follow.reset(Some("/home/ada"));
    assert_eq!(follow.take_due(Instant::now()), None);
    // The browser was opened in the shell's directory; hearing it again is
    // not a change.
    follow.report("/home/ada");
    assert_eq!(follow.take_due(Instant::now()), None);

    follow.reset(None);
    assert_eq!(follow.last_reported(), None);
    follow.report("/home/ada");
    assert!(follow.take_due(Instant::now()).is_some());
}
