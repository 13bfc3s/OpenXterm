use std::time::{Duration, Instant};

use openxterm::controllers::remote_cwd::{pick_probe_cwd, CwdProbes, PROBE_DELAY};

#[test]
fn enter_schedules_one_probe_shortly_after() {
    let now = Instant::now();
    let mut probes = CwdProbes::default();

    probes.command_entered(1, now);

    assert_eq!(probes.take_due(now), None, "not before the cd has run");
    assert_eq!(probes.take_due(now + PROBE_DELAY), Some(1));
    assert_eq!(probes.take_due(now + PROBE_DELAY), None, "only once");
}

#[test]
fn a_shell_that_reports_its_directory_is_never_probed() {
    let now = Instant::now();
    let mut probes = CwdProbes::default();
    probes.command_entered(1, now);

    probes.shell_reports_cwd(1);
    probes.command_entered(1, now);

    assert_eq!(probes.take_due(now + Duration::from_secs(5)), None);
}

/// Typing ahead while a probe runs does not start a second one at once,
/// but is not lost either.
#[test]
fn enter_during_a_probe_waits_for_it_to_finish() {
    let now = Instant::now();
    let mut probes = CwdProbes::default();
    probes.command_entered(1, now);
    let later = now + PROBE_DELAY;
    assert_eq!(probes.take_due(later), Some(1));

    probes.command_entered(1, later);
    assert_eq!(probes.take_due(later + PROBE_DELAY), None);
    probes.finished();
    assert_eq!(probes.take_due(later + PROBE_DELAY), Some(1));
}

#[test]
fn the_next_deadline_is_reported_and_forgetting_clears_it() {
    let now = Instant::now();
    let mut probes = CwdProbes::default();
    probes.command_entered(7, now);
    assert_eq!(probes.next_deadline(), Some(now + PROBE_DELAY));

    probes.forget(&7);
    assert_eq!(probes.next_deadline(), None);
}

const TWO_TABS: &str = "OXCWD\tpid-1\t/dev/pts/1\t/tmp\n\
                        OXCWD\tpid-2\t/dev/pts/2\t/usr/share\n\
                        OXNEWEST\t/dev/pts/2\n";

#[test]
fn the_tab_marker_picks_its_own_shell() {
    assert_eq!(
        pick_probe_cwd(TWO_TABS, Some("pid-1")).as_deref(),
        Some("/tmp")
    );
    assert_eq!(
        pick_probe_cwd(TWO_TABS, Some("pid-2")).as_deref(),
        Some("/usr/share")
    );
}

/// Shells with markers, none of them this tab's: the tab's shell is not on
/// this connection, and another tab's directory must not be shown for it.
#[test]
fn another_tabs_shell_is_never_taken_for_this_one() {
    assert_eq!(pick_probe_cwd(TWO_TABS, Some("pid-9")), None);
}

#[test]
fn without_markers_a_lone_shell_is_the_answer() {
    let output = "OXCWD\t-\t/dev/pts/0\t/srv/app\nOXNEWEST\t/dev/pts/0\n";

    assert_eq!(
        pick_probe_cwd(output, Some("pid-1")).as_deref(),
        Some("/srv/app")
    );
}

/// A server that drops the marker: the shell used last is the one the user
/// just pressed Enter in.
#[test]
fn without_markers_the_most_recently_used_shell_wins() {
    let output = "OXCWD\t-\t/dev/pts/1\t/tmp\n\
                  OXCWD\t-\t/dev/pts/2\t/var/log\n\
                  OXNEWEST\t/dev/pts/2\n";

    assert_eq!(
        pick_probe_cwd(output, Some("pid-1")).as_deref(),
        Some("/var/log")
    );
}

#[test]
fn nothing_found_or_a_strange_path_is_no_answer() {
    assert_eq!(pick_probe_cwd("", Some("a")), None);
    assert_eq!(pick_probe_cwd("OXNEWEST\t\n", None), None);
    assert_eq!(
        pick_probe_cwd("OXCWD\t-\t/dev/pts/0\trelative/dir\n", None),
        None
    );
    assert_eq!(
        pick_probe_cwd("OXCWD\t-\t/dev/pts/0\t/tmp/\u{1b}[2J\n", None),
        None
    );
}
