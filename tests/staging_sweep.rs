use openxterm::controllers::staging_sweep::{is_stale, staging_owner};

const PREFIX: &str = "openxterm-edits";

#[test]
fn the_owner_is_read_from_the_name() {
    assert_eq!(
        staging_owner("openxterm-edits-4242-9f3a", PREFIX),
        Some(4242)
    );
}

#[test]
fn names_that_are_not_ours_have_no_owner() {
    // The old format, with no process id: left alone, as it cannot be told
    // apart from a running older version's.
    assert_eq!(
        staging_owner("openxterm-edits-4ab99adb5e4773910a963949e717f010", PREFIX),
        None
    );
    assert_eq!(staging_owner("openxterm-edits-12-", PREFIX), None);
    assert_eq!(staging_owner("openxterm-edits--abc", PREFIX), None);
    assert_eq!(staging_owner("openxterm-edits-12a-abc", PREFIX), None);
    assert_eq!(staging_owner("other-12-abc", PREFIX), None);
    assert_eq!(staging_owner("openxterm-editsX-12-abc", PREFIX), None);
}

#[test]
fn only_a_folder_whose_process_has_ended_is_stale() {
    let running = |pid: u32| pid == 7;
    assert!(is_stale("openxterm-edits-5-aa", PREFIX, 1, running));
    assert!(!is_stale("openxterm-edits-7-aa", PREFIX, 1, running));
    // Never this process's own.
    assert!(!is_stale("openxterm-edits-1-aa", PREFIX, 1, |_| false));
    assert!(!is_stale("openxterm-edits-aa", PREFIX, 1, |_| false));
}
