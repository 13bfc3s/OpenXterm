//! The Home view's recents list: a set ordered by recency, filtered on read.

use openxterm::controllers::recent_sessions::{
    recent_session_label, recent_sessions_to_show, record_recent_session, relative_time_label,
    RECENT_SESSION_LIMIT,
};

#[test]
fn recents_are_a_set_ordered_by_recency() {
    use openxterm::workspace_state::TabOrigin;

    let session = |name: &str| TabOrigin::Session {
        name: name.to_string(),
    };
    let mut recents = Vec::new();

    record_recent_session(&mut recents, session("alpha"), 100, RECENT_SESSION_LIMIT);
    record_recent_session(&mut recents, session("beta"), 200, RECENT_SESSION_LIMIT);
    // Newest first.
    assert_eq!(recents[0].origin, session("beta"));
    assert_eq!(recents[1].origin, session("alpha"));

    // Re-attaching moves to the front and refreshes the timestamp instead of
    // duplicating the entry.
    record_recent_session(&mut recents, session("alpha"), 300, RECENT_SESSION_LIMIT);
    assert_eq!(recents.len(), 2);
    assert_eq!(recents[0].origin, session("alpha"));
    assert_eq!(recents[0].last_attached, 300);

    // A local shell and an SFTP tab for the same name are distinct entries.
    record_recent_session(
        &mut recents,
        TabOrigin::Sftp {
            name: "alpha".to_string(),
        },
        400,
        RECENT_SESSION_LIMIT,
    );
    record_recent_session(
        &mut recents,
        TabOrigin::Local { profile: None },
        500,
        RECENT_SESSION_LIMIT,
    );
    assert_eq!(recents.len(), 4);

    // The cap is honored, dropping the oldest.
    let mut capped = Vec::new();
    for i in 0..10 {
        record_recent_session(&mut capped, session(&format!("s{i}")), i, 3);
    }
    assert_eq!(capped.len(), 3);
    assert_eq!(capped[0].origin, session("s9"));
    // A zero limit still keeps the newest entry rather than emptying the list.
    let mut one = Vec::new();
    record_recent_session(&mut one, session("only"), 1, 0);
    assert_eq!(one.len(), 1);
}

#[test]
fn recents_drop_rows_whose_session_no_longer_exists() {
    use openxterm::workspace_state::TabOrigin;

    let mut recents = Vec::new();
    record_recent_session(
        &mut recents,
        TabOrigin::Session {
            name: "kept".to_string(),
        },
        100,
        RECENT_SESSION_LIMIT,
    );
    record_recent_session(
        &mut recents,
        TabOrigin::Sftp {
            name: "renamed-away".to_string(),
        },
        200,
        RECENT_SESSION_LIMIT,
    );
    record_recent_session(
        &mut recents,
        TabOrigin::Local { profile: None },
        300,
        RECENT_SESSION_LIMIT,
    );

    let known = vec!["kept".to_string()];
    let shown = recent_sessions_to_show(&recents, &known, RECENT_SESSION_LIMIT);

    // The renamed/deleted session is gone; the local shell survives because it
    // does not depend on a stored session.
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].origin, TabOrigin::Local { profile: None });
    assert_eq!(
        shown[1].origin,
        TabOrigin::Session {
            name: "kept".to_string()
        }
    );

    // The display limit is applied after filtering.
    assert_eq!(recent_sessions_to_show(&recents, &known, 1).len(), 1);
    // Nothing known at all still keeps local shells.
    assert_eq!(recent_sessions_to_show(&recents, &[], 10).len(), 1);
}

#[test]
fn recent_rows_are_labelled_by_what_they_reattach() {
    use openxterm::workspace_state::TabOrigin;

    assert_eq!(
        recent_session_label(&TabOrigin::Local { profile: None }),
        "Local shell"
    );
    assert_eq!(
        recent_session_label(&TabOrigin::Local {
            profile: Some("dev".to_string())
        }),
        "Local shell (dev)"
    );
    assert_eq!(
        recent_session_label(&TabOrigin::Session {
            name: "core1-den".to_string()
        }),
        "core1-den"
    );
    // SFTP is disambiguated from the plain SSH session of the same name.
    assert_eq!(
        recent_session_label(&TabOrigin::Sftp {
            name: "core1-den".to_string()
        }),
        "core1-den (SFTP)"
    );
}

#[test]
fn relative_time_labels_are_coarse_and_never_underflow() {
    assert_eq!(relative_time_label(100, 100), "just now");
    assert_eq!(relative_time_label(100, 159), "just now");
    assert_eq!(relative_time_label(0, 60), "1m ago");
    assert_eq!(relative_time_label(0, 3599), "59m ago");
    assert_eq!(relative_time_label(0, 3600), "1h ago");
    assert_eq!(relative_time_label(0, 86_399), "23h ago");
    assert_eq!(relative_time_label(0, 86_400), "1d ago");
    assert_eq!(relative_time_label(0, 8 * 86_400), "8d ago");
    // A clock that moved backwards must not panic or wrap around.
    assert_eq!(relative_time_label(500, 100), "just now");
}
