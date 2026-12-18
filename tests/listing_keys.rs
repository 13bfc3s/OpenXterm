use openxterm::controllers::listing_keys::{
    listing_action, move_target, pane_after, Held, ListingAction, ListingKey, Move, PaneSide,
};
use openxterm::controllers::multi_select::MultiSelect;

const PLAIN: Held = Held {
    shift: false,
    ctrl: false,
    alt: false,
};
const SHIFT: Held = Held {
    shift: true,
    ctrl: false,
    alt: false,
};
const ALT: Held = Held {
    shift: false,
    ctrl: false,
    alt: true,
};
const CTRL: Held = Held {
    shift: false,
    ctrl: true,
    alt: false,
};

#[test]
fn arrows_move_and_shift_extends() {
    assert_eq!(
        listing_action(ListingKey::Down, PLAIN),
        Some(ListingAction::Move {
            to: Move::Next,
            extend: false
        })
    );
    assert_eq!(
        listing_action(ListingKey::Up, SHIFT),
        Some(ListingAction::Move {
            to: Move::Previous,
            extend: true
        })
    );
    assert_eq!(
        listing_action(ListingKey::End, SHIFT),
        Some(ListingAction::Move {
            to: Move::Last,
            extend: true
        })
    );
}

#[test]
fn alt_enter_opens_the_settings() {
    assert_eq!(
        listing_action(ListingKey::Enter, ALT),
        Some(ListingAction::Properties)
    );
}

#[test]
fn backspace_and_alt_up_go_to_the_parent() {
    assert_eq!(
        listing_action(ListingKey::Backspace, PLAIN),
        Some(ListingAction::Parent)
    );
    assert_eq!(
        listing_action(ListingKey::Up, ALT),
        Some(ListingAction::Parent)
    );
}

#[test]
fn the_file_manager_keys() {
    assert_eq!(
        listing_action(ListingKey::Enter, PLAIN),
        Some(ListingAction::Open)
    );
    assert_eq!(
        listing_action(ListingKey::F2, PLAIN),
        Some(ListingAction::Rename)
    );
    assert_eq!(
        listing_action(ListingKey::F5, PLAIN),
        Some(ListingAction::Refresh)
    );
    assert_eq!(
        listing_action(ListingKey::Delete, PLAIN),
        Some(ListingAction::Delete)
    );
    assert_eq!(
        listing_action(ListingKey::Escape, PLAIN),
        Some(ListingAction::Escape)
    );
}

/// Ctrl+arrows and the like are not the listing's: the window's own
/// shortcuts (Ctrl+Shift+arrows move between panes) must still reach it.
#[test]
fn chords_with_other_modifiers_are_left_alone() {
    assert_eq!(listing_action(ListingKey::Down, CTRL), None);
    assert_eq!(listing_action(ListingKey::Enter, SHIFT), None);
    assert_eq!(listing_action(ListingKey::Delete, CTRL), None);
    assert_eq!(listing_action(ListingKey::Down, ALT), None);
}

#[test]
fn moves_stop_at_the_ends_and_start_at_the_top() {
    assert_eq!(move_target(None, Move::Next, 3), Some(0));
    assert_eq!(move_target(None, Move::Previous, 3), Some(0));
    assert_eq!(move_target(Some(2), Move::Next, 3), Some(2));
    assert_eq!(move_target(Some(0), Move::Previous, 3), Some(0));
    assert_eq!(move_target(Some(1), Move::Last, 3), Some(2));
    assert_eq!(move_target(Some(1), Move::First, 3), Some(0));
    assert_eq!(move_target(None, Move::Next, 0), None);
}

#[test]
fn stepping_selects_the_row_and_shift_selects_the_run() {
    let order = ["a", "b", "c", "d"];
    let mut selection = MultiSelect::default();
    assert_eq!(
        selection.step(Move::Next, false, &order).as_deref(),
        Some("a")
    );
    selection.step(Move::Next, false, &order);
    assert_eq!(selection.names(), ["b"]);
    assert_eq!(selection.cursor(), Some("b"));

    selection.step(Move::Next, true, &order);
    selection.step(Move::Next, true, &order);
    assert_eq!(selection.names(), ["b", "c", "d"]);
    assert_eq!(selection.cursor(), Some("d"));

    // Back past the anchor: the run turns around it.
    selection.step(Move::First, true, &order);
    assert_eq!(selection.names(), ["a", "b"]);
}

#[test]
fn a_click_puts_the_cursor_where_the_keys_carry_on_from() {
    let order = ["a", "b", "c"];
    let mut selection = MultiSelect::default();
    selection.click(
        "c",
        openxterm::controllers::multi_select::ClickKind::Replace,
        &order,
    );
    selection.step(Move::Previous, false, &order);
    assert_eq!(selection.names(), ["b"]);
}

#[test]
fn a_cursor_row_that_disappears_is_forgotten() {
    let mut selection = MultiSelect::default();
    selection.step(Move::Last, false, &["a", "b"]);
    selection.retain_listed(&["a"]);
    assert_eq!(selection.cursor(), None);
    selection.step(Move::Next, false, &["a"]);
    assert_eq!(selection.names(), ["a"]);
}

#[test]
fn tab_and_ctrl_arrows_move_between_panes() {
    assert_eq!(
        listing_action(ListingKey::Tab, PLAIN),
        Some(ListingAction::Pane(PaneSide::Other))
    );
    assert_eq!(
        listing_action(ListingKey::Left, CTRL),
        Some(ListingAction::Pane(PaneSide::Left))
    );
    assert_eq!(
        listing_action(ListingKey::Right, CTRL),
        Some(ListingAction::Pane(PaneSide::Right))
    );
    // Plain Left and Right do nothing in a list; Shift+Tab is not a switch.
    assert_eq!(listing_action(ListingKey::Left, PLAIN), None);
    assert_eq!(listing_action(ListingKey::Tab, SHIFT), None);
}

#[test]
fn the_pane_after_a_switch() {
    assert!(pane_after(false, PaneSide::Other));
    assert!(!pane_after(true, PaneSide::Other));
    assert!(!pane_after(true, PaneSide::Left));
    assert!(pane_after(false, PaneSide::Right));
    assert!(pane_after(true, PaneSide::Right));
}

#[test]
fn the_cursor_follows_a_session_renamed_in_the_editor() {
    use openxterm::controllers::listing_keys::cursor_after_save;
    // Edited the cursor's session and renamed it: the cursor goes with it.
    assert_eq!(
        cursor_after_save(Some("kbtest"), Some("kbtest"), "kbtest-renamed").as_deref(),
        Some("kbtest-renamed")
    );
    // A new session: the cursor goes to it.
    assert_eq!(
        cursor_after_save(Some("box"), None, "new").as_deref(),
        Some("new")
    );
    assert_eq!(cursor_after_save(None, None, "new").as_deref(), Some("new"));
    // Some other session edited: the cursor stays.
    assert_eq!(
        cursor_after_save(Some("box"), Some("other"), "other2").as_deref(),
        Some("box")
    );
    assert_eq!(cursor_after_save(None, Some("other"), "other"), None);
}
