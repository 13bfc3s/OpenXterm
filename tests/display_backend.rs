use openxterm::controllers::display_backend::use_x11_backend;

/// On a Wayland desktop with XWayland, X11 is the default: it is what makes
/// dropping files from a file manager work.
#[test]
fn a_wayland_desktop_uses_xwayland_by_default() {
    assert!(use_x11_backend(false, true, true, None));
    assert!(
        !use_x11_backend(true, true, true, None),
        "the setting opts out"
    );
}

#[test]
fn the_environment_override_wins_for_one_run() {
    assert!(!use_x11_backend(false, true, true, Some("wayland")));
    assert!(use_x11_backend(true, true, true, Some("X11")));
    assert!(use_x11_backend(true, true, true, Some("xwayland")));
    assert!(use_x11_backend(false, true, true, Some("something else")));
}

/// Nothing to choose without both: plain X11 is X11 already, and a Wayland
/// session without XWayland has only Wayland.
#[test]
fn without_both_displays_nothing_is_forced() {
    assert!(!use_x11_backend(false, false, true, None));
    assert!(!use_x11_backend(false, true, false, Some("x11")));
}
