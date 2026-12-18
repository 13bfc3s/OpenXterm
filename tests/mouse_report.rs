use openxterm::controllers::mouse_report::{
    button_reports, held_button, motion_report, wheel_button, ButtonEdge, Report,
};

fn edges(list: &[(u8, bool, bool)]) -> Vec<ButtonEdge> {
    list.iter()
        .map(|&(code, pressed, released)| ButtonEdge {
            code,
            pressed,
            released,
        })
        .collect()
}

#[test]
fn a_press_is_forwarded_and_remembered_for_the_primary_button() {
    let (reports, forwarded) = button_reports(&edges(&[(0, true, false)]), false, false);
    assert_eq!(
        reports,
        vec![Report {
            code: 0,
            press: true
        }]
    );
    assert!(forwarded);
}

#[test]
fn shift_reserves_new_presses_for_selection() {
    let (reports, forwarded) =
        button_reports(&edges(&[(0, true, false), (2, true, false)]), true, false);
    assert!(reports.is_empty());
    assert!(!forwarded);
}

#[test]
fn a_primary_release_pairs_with_a_forwarded_press_even_with_shift() {
    let (reports, forwarded) = button_reports(&edges(&[(0, false, true)]), true, true);
    assert_eq!(
        reports,
        vec![Report {
            code: 0,
            press: false
        }]
    );
    assert!(!forwarded);
}

#[test]
fn a_primary_release_without_a_forwarded_press_is_dropped() {
    let (reports, forwarded) = button_reports(&edges(&[(0, false, true)]), false, false);
    assert!(reports.is_empty());
    assert!(!forwarded);
}

#[test]
fn press_and_release_in_one_frame_both_go_through() {
    let (reports, forwarded) = button_reports(&edges(&[(0, true, true)]), false, false);
    assert_eq!(
        reports,
        vec![
            Report {
                code: 0,
                press: true
            },
            Report {
                code: 0,
                press: false
            }
        ]
    );
    assert!(!forwarded);
}

#[test]
fn other_buttons_release_unless_shift_is_held() {
    let (reports, _) = button_reports(&edges(&[(1, false, true)]), false, false);
    assert_eq!(
        reports,
        vec![Report {
            code: 1,
            press: false
        }]
    );
    let (reports, _) = button_reports(&edges(&[(1, false, true)]), true, false);
    assert!(reports.is_empty());
}

#[test]
fn the_wheel_reports_buttons_64_and_65_unless_shifted_or_still() {
    assert_eq!(wheel_button(3.0, false), Some(64));
    assert_eq!(wheel_button(-3.0, false), Some(65));
    assert_eq!(wheel_button(0.0, false), None);
    assert_eq!(wheel_button(3.0, true), None);
}

#[test]
fn the_held_button_is_the_one_changing_this_frame_else_a_forwarded_primary() {
    assert_eq!(
        held_button(&edges(&[(0, false, false), (2, true, false)]), false),
        Some(2)
    );
    assert_eq!(held_button(&edges(&[(0, false, false)]), true), Some(0));
    assert_eq!(held_button(&edges(&[(0, false, false)]), false), None);
}

#[test]
fn motion_reports_only_on_entering_a_new_cell_and_never_with_shift() {
    assert_eq!(
        motion_report(Some(32), false, Some((1, 1)), (2, 1)),
        Some(32)
    );
    assert_eq!(motion_report(Some(32), false, Some((2, 1)), (2, 1)), None);
    assert_eq!(motion_report(Some(32), false, None, (0, 0)), Some(32));
    assert_eq!(motion_report(Some(32), true, None, (0, 0)), None);
    assert_eq!(motion_report(None, false, None, (0, 0)), None);
}
