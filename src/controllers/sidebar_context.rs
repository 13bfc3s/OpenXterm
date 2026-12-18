//! The sidebar's mode as the focused tab moves between remote sessions and
//! everything else.
//!
//! Remote files exists only beside a remote session, so focusing a local tab
//! (a shell, or the editor a remote file was opened in) moves the sidebar to
//! Sessions. That move was the program's, not the user's, and it used to
//! stick: back on the remote tab, the files were gone until the rail was
//! clicked again. So the move is remembered and undone on return, unless the
//! user picked a mode of their own in between.

use crate::ui_prefs::SidebarMode;

/// Where the sidebar should be for this frame's context, and the mode to go
/// back to when a remote session is focused again.
///
/// `current` is the mode shown now, `restore` what an earlier automatic move
/// left to undo, `has_remote` whether the focused tab has a remote side.
pub fn sidebar_for_context(
    current: SidebarMode,
    restore: Option<SidebarMode>,
    has_remote: bool,
) -> (SidebarMode, Option<SidebarMode>) {
    match (has_remote, current, restore) {
        // Remote files has nothing to show: step aside, and remember why.
        (false, SidebarMode::RemoteFiles, _) => {
            (SidebarMode::Sessions, Some(SidebarMode::RemoteFiles))
        }
        // Back beside a remote session, still where the program put it: undo.
        (true, SidebarMode::Sessions, Some(previous)) => (previous, None),
        // Back, but the user chose something else meanwhile: theirs stands.
        (true, current, Some(_)) => (current, None),
        _ => (current, restore),
    }
}
