//! What is written to disk and when: the prefs save deadline, workspace
//! autosave timing, the last saved layout, the writer thread's busy flag and
//! the workspace controller.

pub(super) struct Persistence {
    /// Coalesces wheel/pinch preference changes into one disk write after
    /// the gesture settles, keeping synchronous I/O off continuous frames.
    pub(super) prefs_save_deadline: Option<std::time::Instant>,
    /// When the live layout was last compared against the workspace file.
    pub(super) workspace_checked: Option<std::time::Instant>,
    /// What is actually on disk, so an unchanged layout is not rewritten.
    ///
    /// Written by the thread that does the writing, and only once the write has
    /// landed — an optimistic record would retire a layout that never reached
    /// the disk, which on a full one is exactly when it matters.
    pub(super) saved_workspace:
        std::sync::Arc<std::sync::Mutex<Option<crate::workspace_state::WorkspaceState>>>,
    /// Whether a write is already on its way, so two never race for the file.
    pub(super) workspace_writing: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(super) terminal_workspace:
        crate::controllers::terminal_workspace::TerminalWorkspaceController,
}

impl Default for Persistence {
    fn default() -> Self {
        Self {
            prefs_save_deadline: None,
            workspace_checked: None,
            saved_workspace: std::sync::Arc::new(std::sync::Mutex::new(None)),
            workspace_writing: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            terminal_workspace:
                crate::controllers::terminal_workspace::TerminalWorkspaceController::new(
                    crate::workspace_state::WorkspaceState::load(),
                ),
        }
    }
}
