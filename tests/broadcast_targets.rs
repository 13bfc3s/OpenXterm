use openxterm::controllers::broadcast_targets::{
    broadcast_counts, broadcast_summary, broadcast_targets,
};
use openxterm::controllers::terminal_store::TerminalId;

fn id(raw: u64) -> TerminalId {
    TerminalId::from_raw(raw)
}

/// Three bound panes, the middle one excluded, plus a blank slot.
fn tab() -> Vec<(Option<TerminalId>, bool)> {
    vec![
        (Some(id(1)), false),
        (Some(id(2)), true),
        (None, false),
        (Some(id(3)), false),
    ]
}

#[test]
fn broadcast_reaches_every_bound_pane_the_user_did_not_exclude() {
    assert_eq!(broadcast_targets(true, tab()), vec![id(1), id(3)]);
}

#[test]
fn a_blank_pane_is_not_a_target() {
    // Not because it is excluded — because there is no process behind it.
    // Excluding it would be a setting on nothing.
    let blanks = vec![(None, false), (None, true)];
    assert!(broadcast_targets(true, blanks).is_empty());
}

#[test]
fn broadcast_off_reaches_nothing() {
    // The guard lives in the rule rather than at each call site: a fan-out
    // that forgets to check the toggle types into every session at once, and
    // that is not a mistake a user can undo.
    assert!(broadcast_targets(false, tab()).is_empty());
}

#[test]
fn targets_come_back_in_pane_order() {
    let ordered = vec![
        (Some(id(9)), false),
        (Some(id(4)), false),
        (Some(id(7)), false),
    ];
    assert_eq!(broadcast_targets(true, ordered), vec![id(9), id(4), id(7)]);
}

#[test]
fn every_target_appears_exactly_once() {
    // The model says a terminal is bound to at most one pane, so this holds by
    // construction — and if it ever stops holding, a broadcast would deliver
    // each keystroke twice to the same shell, which is the bug this pins.
    let targets = broadcast_targets(true, tab());
    let mut seen = targets.clone();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), targets.len());
}

#[test]
fn counts_speak_in_bound_panes_not_slots() {
    // The old label summed every tab's pane count, blanks included, and so
    // promised to reach sessions that do not exist.
    assert_eq!(broadcast_counts(tab()), (2, 3));
}

#[test]
fn counts_of_an_empty_layout_are_zero() {
    let blanks = vec![(None, false), (None, false)];
    assert_eq!(broadcast_counts(blanks), (0, 0));
    let nothing: Vec<(Option<TerminalId>, bool)> = Vec::new();
    assert_eq!(broadcast_counts(nothing), (0, 0));
}

#[test]
fn the_summary_says_all_only_when_it_means_all() {
    assert_eq!(broadcast_summary(0, 0), "no panes");
    assert_eq!(broadcast_summary(3, 3), "all 3 panes");
    assert_eq!(broadcast_summary(2, 3), "2 of 3 panes");
    assert_eq!(broadcast_summary(0, 3), "0 of 3 panes");
}

#[test]
fn the_summary_matches_what_the_fan_out_will_do() {
    let (included, total) = broadcast_counts(tab());
    assert_eq!(broadcast_targets(true, tab()).len(), included);
    assert!(
        included <= total,
        "the label must never promise more than it counts"
    );
}
