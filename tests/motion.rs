use openxterm::controllers::motion::{
    bell_cue, blink_hidden, desktop_reduces_motion, reduces_motion, BellCue, BELL_BORDER_SECONDS,
    BELL_FLASH_SECONDS,
};
use openxterm::ui_prefs::{ReduceMotion, TerminalBell};

#[test]
fn gnome_animations_off_means_reduce_motion() {
    assert_eq!(desktop_reduces_motion("false\n"), Some(true));
    assert_eq!(desktop_reduces_motion("true"), Some(false));
    assert_eq!(
        desktop_reduces_motion("No such schema “org.gnome.desktop.interface”"),
        None
    );
    assert_eq!(desktop_reduces_motion(""), None);
}

#[test]
fn the_preference_wins_and_system_follows_the_desktop() {
    assert!(reduces_motion(ReduceMotion::On, Some(false)));
    assert!(!reduces_motion(ReduceMotion::Off, Some(true)));
    assert!(reduces_motion(ReduceMotion::System, Some(true)));
    assert!(!reduces_motion(ReduceMotion::System, Some(false)));
    // Unreadable: motion stays on.
    assert!(!reduces_motion(ReduceMotion::System, None));
}

#[test]
fn the_whole_terminal_bell_fades() {
    assert_eq!(
        bell_cue(TerminalBell::Visual, 0.0, false),
        BellCue::Wash(1.0)
    );
    match bell_cue(TerminalBell::Visual, BELL_FLASH_SECONDS / 2.0, false) {
        BellCue::Wash(alpha) => assert!((alpha - 0.5).abs() < 1e-3),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        bell_cue(TerminalBell::Visual, BELL_FLASH_SECONDS, false),
        BellCue::None
    );
}

#[test]
fn the_border_bell_fades_and_never_washes_the_terminal() {
    assert_eq!(
        bell_cue(TerminalBell::Border, 0.0, false),
        BellCue::Border(1.0)
    );
    match bell_cue(TerminalBell::Border, BELL_BORDER_SECONDS / 2.0, false) {
        BellCue::Border(alpha) => assert!((alpha - 0.5).abs() < 1e-3),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        bell_cue(TerminalBell::Border, BELL_BORDER_SECONDS, false),
        BellCue::None
    );
}

#[test]
fn with_reduced_motion_either_bell_is_a_still_border_for_a_moment() {
    for mode in [TerminalBell::Border, TerminalBell::Visual] {
        assert_eq!(bell_cue(mode, 0.0, true), BellCue::Border(1.0));
        assert_eq!(
            bell_cue(mode, BELL_BORDER_SECONDS - 0.01, true),
            BellCue::Border(1.0)
        );
        assert_eq!(bell_cue(mode, BELL_BORDER_SECONDS, true), BellCue::None);
    }
}

#[test]
fn no_bell_when_it_is_off_or_has_not_rung() {
    assert_eq!(bell_cue(TerminalBell::Off, 0.0, false), BellCue::None);
    assert_eq!(bell_cue(TerminalBell::Off, 0.0, true), BellCue::None);
    assert_eq!(bell_cue(TerminalBell::Visual, -1.0, true), BellCue::None);
    assert_eq!(bell_cue(TerminalBell::Border, -1.0, false), BellCue::None);
}

#[test]
fn blinking_text_stays_lit_with_reduced_motion() {
    assert!(blink_hidden(0.7, false));
    assert!(!blink_hidden(0.2, false));
    assert!(!blink_hidden(0.7, true));
}
