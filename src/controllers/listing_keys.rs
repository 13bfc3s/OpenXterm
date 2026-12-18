//! What a key does in a file listing that has the keyboard.
//!
//! The file-manager keys: arrows move (Shift extends the selection), Home and
//! End jump to the ends, Enter opens, Backspace or Alt+Up goes to the parent
//! folder, F2 renames, Alt+Enter opens the entry's settings, Delete
//! deletes, F5 refreshes, Escape clears the
//! selection and, with nothing selected, hands the keyboard back; in a
//! two-pane view, Tab or Ctrl+Left/Right moves between the panes. These only
//! apply while the listing has focus; otherwise the keys belong to the
//! terminal.

/// The keys a listing answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingKey {
    Up,
    Down,
    Home,
    End,
    Enter,
    Backspace,
    F2,
    F5,
    Delete,
    Escape,
    Tab,
    Left,
    Right,
}

/// The modifiers held with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// Where a move goes in the listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Previous,
    Next,
    First,
    Last,
}

/// What the key asks the listing to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingAction {
    /// Move the keyboard cursor; `extend` selects the run from the anchor.
    Move {
        to: Move,
        extend: bool,
    },
    /// Go into the folder under the cursor, or edit the file; for a saved
    /// session, connect.
    Open,
    /// The entry's settings: a saved session's edit wizard.
    Properties,
    /// Go to the parent folder.
    Parent,
    Rename,
    Delete,
    Refresh,
    /// Clear the selection, or with nothing selected, leave the listing.
    Escape,
    /// Move to the other pane of a two-pane view (the SFTP workspace).
    Pane(PaneSide),
}

/// Which pane [`ListingAction::Pane`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneSide {
    /// Tab: whichever one this is not.
    Other,
    /// Ctrl+Left.
    Left,
    /// Ctrl+Right.
    Right,
}

/// Whether the right-hand pane has the keys after `side`, from `right`.
pub fn pane_after(right: bool, side: PaneSide) -> bool {
    match side {
        PaneSide::Other => !right,
        PaneSide::Left => false,
        PaneSide::Right => true,
    }
}

/// The action for `key` with `held`, or `None` for a chord the listing
/// leaves alone (Ctrl+arrows, for one, stay free for other uses).
pub fn listing_action(key: ListingKey, held: Held) -> Option<ListingAction> {
    let plain = held == Held::default();
    let shift_only = held
        == Held {
            shift: true,
            ..Held::default()
        };
    let alt_only = held
        == Held {
            alt: true,
            ..Held::default()
        };
    let ctrl_only = held
        == Held {
            ctrl: true,
            ..Held::default()
        };
    let movement = |to| {
        (plain || shift_only).then_some(ListingAction::Move {
            to,
            extend: shift_only,
        })
    };
    match key {
        ListingKey::Up if alt_only => Some(ListingAction::Parent),
        ListingKey::Up => movement(Move::Previous),
        ListingKey::Down => movement(Move::Next),
        ListingKey::Home => movement(Move::First),
        ListingKey::End => movement(Move::Last),
        ListingKey::Enter if alt_only => Some(ListingAction::Properties),
        ListingKey::Enter => plain.then_some(ListingAction::Open),
        ListingKey::Backspace => plain.then_some(ListingAction::Parent),
        ListingKey::F2 => plain.then_some(ListingAction::Rename),
        ListingKey::F5 => plain.then_some(ListingAction::Refresh),
        ListingKey::Delete => plain.then_some(ListingAction::Delete),
        ListingKey::Escape => plain.then_some(ListingAction::Escape),
        ListingKey::Tab => plain.then_some(ListingAction::Pane(PaneSide::Other)),
        ListingKey::Left => ctrl_only.then_some(ListingAction::Pane(PaneSide::Left)),
        ListingKey::Right => ctrl_only.then_some(ListingAction::Pane(PaneSide::Right)),
    }
}

/// The index `to` lands on in a listing of `len` entries, from the cursor at
/// `from` (`None` when no row has it yet: then Next and Previous start at
/// the first row). `None` for an empty listing.
pub fn move_target(from: Option<usize>, to: Move, len: usize) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(match (to, from) {
        (Move::First, _) | (Move::Next | Move::Previous, None) => 0,
        (Move::Last, _) => last,
        (Move::Next, Some(at)) => (at + 1).min(last),
        (Move::Previous, Some(at)) => at.saturating_sub(1).min(last),
    })
}

/// Where a listing's keyboard cursor goes after the session editor saves
/// `saved`: onto it when the editor was editing the cursor's session (whose
/// name a rename may have changed) or creating a new one; otherwise it stays.
///
/// It stayed on the old name after a rename, which no row has any more, so
/// Delete and Enter from the list did nothing (found in the keyboard-only
/// pass of #150).
pub fn cursor_after_save(
    cursor: Option<&str>,
    edited: Option<&str>,
    saved: &str,
) -> Option<String> {
    match edited {
        None => Some(saved.to_string()),
        Some(edited) if cursor == Some(edited) => Some(saved.to_string()),
        Some(_) => cursor.map(str::to_string),
    }
}
