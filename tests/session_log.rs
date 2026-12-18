use openxterm::controllers::session_log::{
    end_marker, final_screen, start_marker, Stamp, MAX_LABEL_CHARS,
};

fn stamp(utc_offset_minutes: i32) -> Stamp {
    Stamp {
        year: 2026,
        month: 3,
        day: 7,
        hour: 9,
        minute: 5,
        second: 2,
        utc_offset_minutes,
    }
}

#[test]
fn a_stamp_names_its_offset_from_utc() {
    assert_eq!(stamp(60).render(), "2026-03-07 09:05:02 +01:00");
    assert_eq!(stamp(-330).render(), "2026-03-07 09:05:02 -05:30");
    assert_eq!(stamp(0).render(), "2026-03-07 09:05:02 +00:00");
}

#[test]
fn markers_frame_a_session_by_name_and_time() {
    assert_eq!(
        start_marker("remote", &stamp(0)),
        "=== remote | connected 2026-03-07 09:05:02 +00:00 ==="
    );
    assert_eq!(
        end_marker("remote", &stamp(0)),
        "=== remote | ended 2026-03-07 09:05:02 +00:00 ==="
    );
}

#[test]
fn a_session_name_cannot_break_a_marker_onto_a_second_line() {
    let marker = start_marker("web\n=== fake | ended\r", &stamp(0));
    assert!(!marker.contains('\n') && !marker.contains('\r'));
    assert!(marker.starts_with("=== web === fake | ended | connected"));
}

#[test]
fn a_blank_or_long_session_name_still_gives_a_readable_marker() {
    assert!(start_marker("  \t ", &stamp(0)).starts_with("=== session | "));
    let long = "x".repeat(MAX_LABEL_CHARS * 2);
    let marker = start_marker(&long, &stamp(0));
    assert!(marker.contains(&"x".repeat(MAX_LABEL_CHARS)));
    assert!(!marker.contains(&"x".repeat(MAX_LABEL_CHARS + 1)));
}

#[test]
fn the_final_screen_drops_only_the_unused_rows_below_the_last_text() {
    let rows = vec![
        String::new(),
        "$ ls".to_string(),
        String::new(),
        "$ exit".to_string(),
        "   ".to_string(),
        String::new(),
    ];
    assert_eq!(
        final_screen(rows),
        vec![
            String::new(),
            "$ ls".to_string(),
            String::new(),
            "$ exit".to_string()
        ]
    );
    assert!(final_screen(vec![String::new(); 24]).is_empty());
}
