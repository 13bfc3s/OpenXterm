//! Modal and confirmation state that is not tied to one panel: About,
//! shortcuts, quit, edit conflicts, credential and certificate prompts, link
//! opening, end-of-session actions.

use super::*;

#[derive(Default)]
pub(super) struct Dialogs {
    /// Whether the Help > About window is showing.
    pub(super) about_open: bool,
    /// Whether the Help > Keyboard shortcuts window is showing.
    pub(super) shortcuts_open: bool,
    /// The quit confirmation on screen, with its "Don't ask again" box.
    pub(super) pending_quit: Option<PendingQuit>,
    /// Set once the user confirmed quitting, so the close request that
    /// follows is let through instead of asking again.
    pub(super) quit_confirmed: bool,
    /// A write-back held because the server copy changed since the file was
    /// opened for editing.
    pub(super) edit_conflict: Option<EditConflict>,
    pub(super) ftp_password_prompt: Option<FtpPasswordPrompt>,
    pub(super) certificate_prompt: Option<CertificatePrompt>,
    /// URL Ctrl+clicked in a terminal, awaiting the confirmation dialog
    /// while `warn_before_following_links` is on.
    pub(super) pending_link: Option<String>,
    /// "Don't ask again" checkbox state for the link-confirmation dialog.
    pub(super) link_dialog_dont_ask: bool,
    /// A finished pane's choice from its end-of-session menu: (tab, pane,
    /// action), carried out once the frame's tab borrows are over.
    pub(super) pending_end_action:
        Option<(usize, usize, crate::controllers::session_end::EndAction)>,
    /// A Sessions > Quick connect chosen last frame: handled like Ctrl+K.
    pub(super) quick_connect_requested: bool,
}
