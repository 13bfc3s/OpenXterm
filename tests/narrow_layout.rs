use openxterm::controllers::narrow_layout::{sidebar_width, sidebar_width_range};
use openxterm::ui_prefs::{MAX_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH};

/// The minimum window (900 pixels) at 150% scale is 600 points wide: the
/// saved 293-point sidebar took half of it.
#[test]
fn a_small_window_caps_the_sidebar_to_a_share_of_it() {
    let (min, max) = sidebar_width_range(600.0);
    assert_eq!(min, MIN_SIDEBAR_WIDTH);
    assert!((max - 210.0).abs() < 0.01, "{max}");
    assert!((sidebar_width(293.0, 600.0) - 210.0).abs() < 0.01);
}

#[test]
fn a_large_window_keeps_the_saved_width_and_the_usual_range() {
    assert_eq!(
        sidebar_width_range(1920.0),
        (MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH)
    );
    assert_eq!(sidebar_width(293.0, 1920.0), 293.0);
    assert_eq!(sidebar_width(293.0, 1100.0), 293.0);
}

#[test]
fn the_cap_never_goes_below_a_usable_sidebar() {
    assert_eq!(
        sidebar_width_range(300.0),
        (MIN_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH)
    );
    assert_eq!(sidebar_width(293.0, 300.0), MIN_SIDEBAR_WIDTH);
}
