//! The SFTP workspace tab: its two file browsers, the path bar, entry prompts,
//! the remote-follows-terminal setting, and drag, drop and pick state.

use super::*;

#[derive(Default)]
pub(super) struct SftpView {
    /// Whether the SFTP browser tab is on the strip.
    ///
    /// Opening the browser is what puts it there — the SFTP button, the "SFTP
    /// Browser" section, or launching a session whose kind is SFTP. It was
    /// drawn unconditionally beside Home, which meant a Files tab existed
    /// before anything had been opened. Connecting an SSH session deliberately
    /// does *not* set this: that populates the terminal's own files sidebar,
    /// and a second tab nobody asked for is not the same thing as showing the
    /// files.
    pub(super) tab_open: bool,
    /// Which pane Delete applies to. Updated on every row click.
    pub(super) focus_pane: SftpPane,
    /// A local delete waiting to be confirmed. Destructive operations require
    /// confirmation (docs/architecture/module-boundaries.md), and the local
    /// pane had no delete at all — the key did nothing.
    pub(super) local_delete_prompt: Option<LocalDeletePrompt>,
    pub(super) file_browser: Option<FileBrowser>,
    pub(super) local_browser: Option<FileBrowser>,
    pub(super) path_input: String,
    pub(super) operation: SftpOperationDraft,
    pub(super) operation_preview: Option<String>,
    /// Remote file action started from a listing row and waiting on a dialog:
    /// a name for a rename or new folder, or a yes/no for a delete.
    pub(super) entry_prompt: Option<SftpEntryPrompt>,
    /// The bound session's reported directory, and the move it is owed: the
    /// browser moves when the shell changes directory, not on every prompt.
    pub(super) remote_follow: crate::controllers::cwd_follow::CwdFollow,
    /// Dual-pane transfer awaiting an overwrite/rename/skip decision.
    pub(super) pending_transfer: Option<PendingDualPaneTransfer>,
    /// The SFTP workspace should take the keyboard (a row was clicked, or a
    /// dialog it opened has closed).
    pub(super) focus_workspace: bool,
    /// The workspace row the arrow keys moved to, by pane, scrolled into view
    /// next frame.
    pub(super) workspace_scroll_to: Option<(SftpPane, String)>,
    /// Remote entries dragged out past the window's edge, while the pointer
    /// is outside it: let go there, they are downloaded to a folder the user
    /// picks.
    pub(super) drag_out: Option<Vec<std::path::PathBuf>>,
    /// Remote entries waiting on the folder picker, and where its answer
    /// arrives.
    pub(super) download_pick: Option<(
        Vec<std::path::PathBuf>,
        std::sync::mpsc::Receiver<FolderPick>,
    )>,
    pub(super) upload_pick: Option<(
        remote_files_toolbar::UploadTarget,
        std::sync::mpsc::Receiver<FilesPick>,
    )>,
    /// The Remote files toolbar's Upload…: where the picked files go, fixed
    /// when the picker opened, and where its answer arrives.
    /// What the Remote files browser's Copy or Cut holds, on the session it
    /// came from.
    pub(super) remote_clipboard: Option<RemoteClipboard>,
    /// The remote folder a drop this frame goes into, set by the listing the
    /// pointer is over.
    pub(super) drop_into: Option<std::path::PathBuf>,
    /// Whether files from the desktop are over the window, or were dropped,
    /// this frame; and where the pointer is, when that can be known.
    pub(super) desktop_drag: Option<Option<eframe::egui::Pos2>>,
}
