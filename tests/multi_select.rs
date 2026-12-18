use openxterm::controllers::multi_select::{ClickKind, MultiSelect};

const LISTING: [&str; 5] = ["bin", "docs", "notes.txt", "photo.jpg", "zeta"];

#[test]
fn a_plain_click_selects_one_entry() {
    let mut selection = MultiSelect::default();
    selection.click("docs", ClickKind::Replace, &LISTING);
    selection.click("zeta", ClickKind::Replace, &LISTING);
    assert_eq!(selection.names(), ["zeta"]);
    assert_eq!(selection.single(), Some("zeta"));
}

#[test]
fn ctrl_click_adds_and_removes_and_keeps_listing_order() {
    let mut selection = MultiSelect::default();
    selection.click("zeta", ClickKind::Replace, &LISTING);
    selection.click("bin", ClickKind::Toggle, &LISTING);
    assert_eq!(selection.names(), ["bin", "zeta"]);
    assert_eq!(selection.single(), None);
    selection.click("zeta", ClickKind::Toggle, &LISTING);
    assert_eq!(selection.names(), ["bin"]);
}

#[test]
fn shift_click_selects_the_run_from_the_anchor_either_way() {
    let mut selection = MultiSelect::default();
    selection.click("docs", ClickKind::Replace, &LISTING);
    selection.click("photo.jpg", ClickKind::Extend, &LISTING);
    assert_eq!(selection.names(), ["docs", "notes.txt", "photo.jpg"]);
    // The anchor stays put, so a second Shift+click re-draws the run.
    selection.click("bin", ClickKind::Extend, &LISTING);
    assert_eq!(selection.names(), ["bin", "docs"]);
}

#[test]
fn shift_wins_over_ctrl() {
    assert_eq!(ClickKind::from_modifiers(true, true), ClickKind::Extend);
    assert_eq!(ClickKind::from_modifiers(true, false), ClickKind::Toggle);
    assert_eq!(ClickKind::from_modifiers(false, false), ClickKind::Replace);
}

#[test]
fn a_drag_carries_the_selection_only_when_it_starts_inside_it() {
    let mut selection = MultiSelect::default();
    selection.click("bin", ClickKind::Replace, &LISTING);
    selection.click("docs", ClickKind::Toggle, &LISTING);
    assert_eq!(selection.dragged_from("docs"), ["bin", "docs"]);
    assert_eq!(selection.dragged_from("zeta"), ["zeta"]);
}

#[test]
fn a_refreshed_listing_drops_entries_that_went_away() {
    let mut selection = MultiSelect::default();
    selection.select_all(&LISTING);
    selection.retain_listed(&["docs", "zeta"]);
    assert_eq!(selection.names(), ["docs", "zeta"]);
    selection.clear();
    assert!(selection.names().is_empty());
}
