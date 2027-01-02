//! Keyboard focus ids and accessible names.

/// The focus id the active terminal holds so Tab and the arrow keys reach the
/// shell instead of moving egui's focus.
///
/// One id for the whole application rather than one per pane: only one pane
/// can own the keyboard at a time, and a stable id means the view that gives
/// focus up and the view that takes it are talking about the same thing.
pub(super) fn terminal_keyboard_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("openxterm-terminal-keyboard")
}

/// The id the files sidebar holds egui focus with, so Delete and the arrows
/// reach the listing rather than being forwarded to the shell.
///
/// Focused by a click on a row or by Ctrl+Shift+O, and — like the terminal's —
/// registered as a real widget before it is ever focused. Focusing a bare `Id` handed
/// AccessKit a tree whose focus was not in it and aborted the process; that is
/// not a mistake worth making twice.
pub(super) fn remote_files_keyboard_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("openxterm-remote-files-keyboard")
}

/// The id the saved-sessions list holds egui focus with, so its arrows,
/// Enter and Delete reach the list rather than the shell. Focused by a click
/// on a row or Down from quick connect, through its response, as for
/// [`remote_files_keyboard_id`].
pub(super) fn sessions_keyboard_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("openxterm-sessions-keyboard")
}

/// The id the SFTP workspace's two panes hold egui focus with; the keys act
/// on whichever pane was last touched (`sftp.focus_pane`).
pub(super) fn workspace_keyboard_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("openxterm-sftp-workspace-keyboard")
}

/// The accessible name of the SFTP workspace's keyboard owner.
pub(super) const WORKSPACE_KEYBOARD_ACCESSIBLE_NAME: &str = "SFTP workspace files";

/// The accessible name of the saved-sessions list's keyboard owner.
pub(super) const SESSIONS_KEYBOARD_ACCESSIBLE_NAME: &str = "Saved sessions";
