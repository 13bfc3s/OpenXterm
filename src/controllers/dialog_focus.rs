//! Where the keyboard is while a confirmation dialog is up, and after.
//!
//! A dialog takes the keyboard when it opens, on its default button, so Enter
//! answers it and Tab moves between its buttons; until then the keys went to
//! whatever had them, which for a terminal meant an Enter could reach the
//! shell behind a paste warning. The default is the safe answer whenever the
//! other one cannot be undone: deleting, overwriting someone's change, or
//! running pasted commands is never one keypress from the dialog opening.
//! Escape always cancels. When the dialog closes, the keyboard goes back to
//! where it came from.

/// The confirmation dialogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// Quit OpenXterm and disconnect.
    Quit,
    /// Paste text that could run commands.
    RiskyPaste,
    /// Delete remote files.
    DeleteRemote,
    /// Delete a file or folder on this machine.
    DeleteLocal,
    /// Delete a saved session.
    DeleteSession,
    /// Write back over a file changed on the server.
    EditConflict,
}

/// A dialog's two answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogButton {
    /// The action the dialog asks about.
    Confirm,
    Cancel,
}

/// The button a dialog opens with the keyboard on.
pub fn default_button(dialog: Dialog) -> DialogButton {
    match dialog {
        // Asked for by name (Ctrl+Shift+Q or the window's close button), and
        // nothing is lost that the dialog has not listed.
        Dialog::Quit => DialogButton::Confirm,
        Dialog::RiskyPaste
        | Dialog::DeleteRemote
        | Dialog::DeleteLocal
        | Dialog::DeleteSession
        | Dialog::EditConflict => DialogButton::Cancel,
    }
}

/// Who held the keyboard when a dialog opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardOwner {
    Terminal,
    RemoteFiles,
    /// The saved-sessions list.
    Sessions,
    /// The SFTP workspace's two panes.
    Workspace,
    /// Some other widget, or nothing.
    Other,
}

/// Who gets the keyboard back when a dialog closes. The listings that
/// hold it by name get it back. Anything else, a button or a menu that is
/// gone now, cannot be returned to, so the terminal takes it when one is on
/// screen; otherwise nobody does.
pub fn focus_after(opener: KeyboardOwner, terminal_shown: bool) -> Option<KeyboardOwner> {
    match opener {
        KeyboardOwner::RemoteFiles => Some(KeyboardOwner::RemoteFiles),
        KeyboardOwner::Sessions => Some(KeyboardOwner::Sessions),
        KeyboardOwner::Workspace => Some(KeyboardOwner::Workspace),
        KeyboardOwner::Terminal | KeyboardOwner::Other if terminal_shown => {
            Some(KeyboardOwner::Terminal)
        }
        KeyboardOwner::Terminal | KeyboardOwner::Other => None,
    }
}

/// An end of a dialog's focus ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingEnd {
    First,
    Last,
}

/// Where Tab (`backward` for Shift+Tab) takes the keyboard from a dialog's
/// first or last widget, when it would otherwise leave the dialog: past the
/// last, round to the first; before the first, round to the last. `None`
/// leaves the key to egui, which moves between the widgets in between.
///
/// Without it, Tab from Cancel went to whatever was drawn after the dialog,
/// behind the scrim, and the next Tab to wherever egui started over (found
/// in the keyboard-only pass of #150).
pub fn tab_wraps_to(at_first: bool, at_last: bool, backward: bool) -> Option<RingEnd> {
    match (backward, at_first, at_last) {
        (false, _, true) => Some(RingEnd::First),
        (true, true, _) => Some(RingEnd::Last),
        _ => None,
    }
}

/// Where the session editor puts the keyboard when it opens, or moves to a
/// new step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorFocus {
    /// The connection-type tiles: a new session, before its type is chosen.
    TypeTiles,
    /// The Name field: editing a saved session, whose type is fixed.
    Name,
    /// The type's first field (Host, for SSH): a new session whose type was
    /// just chosen, so the address is what comes next.
    FirstField,
}

pub fn editor_focus(editing: bool, type_chosen: bool) -> EditorFocus {
    match (editing, type_chosen) {
        (true, _) => EditorFocus::Name,
        (false, false) => EditorFocus::TypeTiles,
        (false, true) => EditorFocus::FirstField,
    }
}

/// The search result Up/Down lands on among `count`, from `at`. Down from
/// the field (`None`) takes the first; Up from the first goes back to it.
pub fn result_step(at: Option<usize>, down: bool, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    match (at, down) {
        (None, true) => Some(0),
        (None, false) => None,
        (Some(index), true) => Some((index + 1).min(count - 1)),
        (Some(0), false) => None,
        (Some(index), false) => Some(index - 1),
    }
}

/// The tile an arrow moves to in a row of `count` (the session editor's
/// connection types): Left and Up go back, Right and Down forward, stopping
/// at the ends rather than wrapping, so holding a key cannot lose the place.
pub fn tile_step(at: usize, forward: bool, count: usize) -> usize {
    if forward {
        (at + 1).min(count.saturating_sub(1))
    } else {
        at.saturating_sub(1)
    }
}

/// The choice Up (`forward` false) or Down moves a dropdown to, among
/// `count`, from `at`; a value that is none of the choices starts from the
/// first. Stops at the ends, as [`tile_step`] does.
pub fn choice_step(at: Option<usize>, forward: bool, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    match at {
        Some(at) => Some(tile_step(at, forward, count)),
        None => Some(0),
    }
}
