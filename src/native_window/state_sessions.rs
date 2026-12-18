//! The Sessions sidebar and its dialogs: selection, rename, move-to-group,
//! group edit, pending delete, the new-session wizard, import/export path and
//! the known-hosts removal prompt.

use super::*;

#[derive(Default)]
pub(super) struct SessionsView {
    /// The sidebar session selected by a single click (bounding box + fill).
    pub(super) selected: Option<String>,
    /// In-progress inline session rename: (original name, draft name).
    pub(super) rename: Option<(String, String)>,
    /// A click on the already-selected session row, held until egui's
    /// double-click window passes so it cannot be the first half of a
    /// double-click. `(session, click time)`.
    pub(super) rename_pending: Option<(String, f64)>,
    /// Focus the inline session-rename editor on its first frame.
    pub(super) rename_focus: bool,
    /// In-progress "move session to a new group": (session name, draft group).
    pub(super) moving: Option<(String, String)>,
    /// In-progress Edit-group popover state.
    pub(super) group_edit: Option<GroupEdit>,
    /// A saved session waiting on the delete confirmation.
    pub(super) pending_delete: Option<String>,
    /// The sessions list should take the keyboard (Down from quick connect,
    /// or a dialog it opened has closed).
    pub(super) focus: bool,
    /// The session row the arrow keys moved to, scrolled into view next frame.
    pub(super) scroll_to: Option<String>,
    /// The new/edit-session wizard, when open. `None` means closed; the step
    /// decides whether the type chooser or that kind's fields are shown.
    pub(super) wizard: Option<SessionWizardStep>,
    pub(super) transfer_path: String,
    /// Known-hosts entry (its host-pattern list) awaiting removal
    /// confirmation in the Known hosts view.
    pub(super) pending_known_host_removal: Option<String>,
    /// Which workspace section is open as a floating pop-over window, if any.
    /// Sections live in pop-overs rather than in a tab body so they are
    /// reachable while a terminal is active. One at a time, matching the
    /// single-slot semantics the old workspace tab had - and so one Escape
    /// press cannot dismiss several windows at once.
    pub(super) section_window: Option<&'static str>,
}
