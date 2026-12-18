use openxterm::controllers::session_end::{
    end_action, ending, ending_status, session_end_banner, EndAction, EndKey, Ending,
};

#[test]
fn return_closes_r_restarts_and_s_saves() {
    assert_eq!(end_action([EndKey::Enter]), Some(EndAction::Close));
    assert_eq!(end_action([EndKey::Text("r")]), Some(EndAction::Restart));
    assert_eq!(end_action([EndKey::Text("R")]), Some(EndAction::Restart));
    assert_eq!(end_action([EndKey::Text("s")]), Some(EndAction::Save));
    assert_eq!(end_action([EndKey::Text("S")]), Some(EndAction::Save));
}

/// Anything else is swallowed: there is no process to send it to, and a stray
/// key must not close or restart anything.
#[test]
fn other_keys_do_nothing() {
    assert_eq!(end_action([]), None);
    assert_eq!(end_action([EndKey::Other, EndKey::Text("x")]), None);
    assert_eq!(
        end_action([EndKey::Text("rs")]),
        None,
        "a paste is not a key"
    );
}

#[test]
fn the_first_meaningful_key_in_a_frame_wins() {
    assert_eq!(
        end_action([EndKey::Text("q"), EndKey::Text("s"), EndKey::Enter]),
        Some(EndAction::Save)
    );
}

#[test]
fn the_banner_lists_the_three_choices_and_hides_the_cursor() {
    let banner = session_end_banner(Ending::Stopped(Some(0)));

    assert!(banner.contains("Session stopped"));
    assert!(banner.contains("<Return>"));
    assert!(banner.contains("restart"));
    assert!(banner.contains("save"));
    assert!(!banner.contains("exit code"), "a clean exit needs no code");
    assert!(banner.ends_with("\x1b[?25l"));
}

/// ssh exits 255 when the connection drops; saying so tells that apart from
/// a shell that was told to exit.
#[test]
fn a_failing_exit_code_is_shown() {
    assert!(session_end_banner(Ending::Stopped(Some(255))).contains("(exit code 255)"));
    assert!(!session_end_banner(Ending::Stopped(None)).contains("exit code"));
}

/// `diff` and `cmp` exit 1 when their inputs differ: that is their answer,
/// not a failure, so it must not read like a dropped session.
#[test]
fn a_comparison_reads_its_exit_code_as_the_answer() {
    assert_eq!(ending("diff", Some(1)), Ending::Compared { differ: true });
    assert_eq!(
        ending("/usr/bin/diff", Some(0)),
        Ending::Compared { differ: false }
    );
    assert_eq!(ending("cmp", Some(1)), Ending::Compared { differ: true });

    let banner = session_end_banner(ending("diff", Some(1)));
    assert!(banner.contains("the files differ"));
    assert!(!banner.contains("exit code"));
    assert!(banner.contains("run the comparison again"));
    assert!(session_end_banner(ending("diff", Some(0))).contains("no differences"));
}

#[test]
fn a_comparison_that_could_not_run_is_still_a_failure() {
    assert_eq!(ending("diff", Some(2)), Ending::Stopped(Some(2)));
    assert_eq!(ending("diff", None), Ending::Stopped(None));
    assert!(session_end_banner(ending("diff", Some(2))).contains("(exit code 2)"));
}

#[test]
fn only_comparisons_get_a_comparison_reading() {
    assert_eq!(ending("ssh", Some(1)), Ending::Stopped(Some(1)));
    assert_eq!(ending("mydiff", Some(1)), Ending::Stopped(Some(1)));
}

#[test]
fn the_status_line_says_what_the_comparison_found() {
    assert_eq!(
        ending_status("diff notes.txt", Ending::Compared { differ: true }),
        "'diff notes.txt': the files differ"
    );
    assert_eq!(
        ending_status("remote", Ending::Stopped(Some(255))),
        "'remote' session stopped"
    );
}
