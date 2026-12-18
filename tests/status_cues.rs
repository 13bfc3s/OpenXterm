use openxterm::controllers::remote_files_toolbar::ToolbarButton;
use openxterm::controllers::status_cues::{tab_cue, tunnel_cue, Cue, TabStatus, TunnelStatus};

fn all_distinct(cues: &[Cue]) {
    for (i, a) in cues.iter().enumerate() {
        assert!(!a.text.is_empty());
        for b in &cues[i + 1..] {
            assert_ne!(a.glyph, b.glyph, "{a:?} and {b:?} share a shape");
            assert_ne!(a.text, b.text, "{a:?} and {b:?} share a word");
        }
    }
}

/// Told apart without color: every state has its own shape and word.
#[test]
fn every_tab_state_has_its_own_shape_and_word() {
    all_distinct(&[
        tab_cue(TabStatus::Running),
        tab_cue(TabStatus::Activity),
        tab_cue(TabStatus::Exited),
    ]);
}

#[test]
fn every_tunnel_state_has_its_own_shape_and_word() {
    all_distinct(&[
        tunnel_cue(TunnelStatus::Up),
        tunnel_cue(TunnelStatus::Connecting),
        tunnel_cue(TunnelStatus::Down),
        tunnel_cue(TunnelStatus::Stopped),
    ]);
}

/// The Remote files toolbar is drawn from one table: each button has its own
/// icon and a name a screen reader can announce, which is not just the icon
/// glyph (a private-use codepoint that reads as nothing).
#[test]
fn the_remote_files_toolbar_comes_from_one_table() {
    let buttons = ToolbarButton::ALL;
    for (i, a) in buttons.iter().enumerate() {
        assert!(!a.name().is_empty());
        assert!(
            a.name()
                .chars()
                .all(|ch| !('\u{e000}'..='\u{f8ff}').contains(&ch)),
            "{a:?}'s name is an icon"
        );
        assert!(a.tooltip().starts_with(a.name()));
        for b in &buttons[i + 1..] {
            assert_ne!(a.icon(), b.icon(), "{a:?} and {b:?} share an icon");
            assert_ne!(a.name(), b.name());
        }
    }
    assert_eq!(
        ToolbarButton::Delete.tooltip(),
        "Delete the selection… (Delete)"
    );
    assert_eq!(ToolbarButton::Home.tooltip(), "Home folder");
}
