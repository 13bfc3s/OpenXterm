//! NativeWorkstationApp: its fields and Default.

use super::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum TabView {
    /// The Home landing page: branding, quick actions, and recent sessions.
    #[default]
    Home,
    Terminal(usize),
    /// The SFTP browser: local and remote files side by side.
    ///
    /// A tab rather than a second operating-system window. The window was a
    /// deliberate try and it did not work out — a viewport rendered from
    /// inside `update` put the whole browser on a second code path for focus,
    /// input and layout, and the layout half alone produced two defects before
    /// it ever reached a user. A tab is the same place every other workspace
    /// lives, so it inherits the tab strip, the theme and the keyboard
    /// handling instead of reimplementing them.
    Sftp,
}

/// Progress messages sent from background transfer threads to the UI.
pub(super) enum TransferEvent {
    /// Ask the UI-thread controller to confirm that this job still owns its
    /// saved-session authority before any endpoint work begins.
    Preflight {
        job: u64,
        session_name: String,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
        reply: std::sync::mpsc::SyncSender<bool>,
    },
    /// The operation plan was built (any needed remote-home resolution is
    /// done) and the transfer is now running. `cancel` is the flag the UI
    /// sets to interrupt it.
    Started {
        job: u64,
        session_name: String,
        operation: FileOperationPlan,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
        /// The session's transfer slots are all taken: it shows as queued
        /// until [`TransferEvent::Running`] says it got one.
        queued: bool,
    },
    /// A queued transfer got a slot and is now running.
    Running { job: u64 },
    /// The transfer finished; `result` carries the failure message if any.
    Finished {
        job: u64,
        session_name: String,
        result: Result<(), String>,
    },
    /// A sampled byte-progress update for a running transfer.
    Progress {
        job: u64,
        bytes: u64,
        total: Option<u64>,
    },
    /// The transfer was cancelled mid-flight via its cancellation token.
    Cancelled { job: u64 },
    /// Session authority was revoked before the operation started.
    Aborted { job: u64 },
    /// The operation plan could not be built; nothing was queued.
    Rejected { job: u64, error: String },
}

/// The whole window's state, laid out by concern (ADR 0004).
///
/// The first fields are the application's own state: saved sessions
/// (`model`), open terminals, preferences and notices. Every other field is one
/// concern's group, a struct in its own `state_*.rs` file: view state such
/// as `palette`, `sidebar` or `connect`, and worker state such as `transfers`,
/// `cwd` or `tunnels`, each with the channels its workers report on.
///
/// A new field joins the group whose concern it serves; a new group is a new
/// `state_*.rs` file. Methods that touch one group belong on that group's
/// type, where they can be tested without building the app.
pub(super) struct NativeWorkstationApp {
    pub(super) model: NativeWorkstationModel,
    /// User-facing notices, newest last. Was a single `Option<String>` that
    /// every failure overwrote and every success erased.
    pub(super) notices: crate::notices::Notices,
    pub(super) terminal_tabs: Vec<TerminalTab>,
    /// Every live terminal. Panes name one by id; this owns it, so a pane can
    /// stop showing a terminal without the `Drop` that kills its child.
    pub(super) terminals: TerminalStore,
    pub(super) active_tab: TabView,
    /// Background poller feeding the remote-session status bar; recreated
    /// when the active remote session changes, dropped when none is active.
    pub(super) host_stats_poller: Option<crate::host_stats::HostStatsPoller>,
    pub(super) prefs: UiPrefs,
    /// A handle for waking the UI from a worker thread, captured each frame.
    /// `None` before the first frame, when nothing is on screen to wake.
    pub(super) repaint_ctx: Option<eframe::egui::Context>,
    /// FTP passwords in use, by session; kept only in memory, and no longer
    /// than [`NativeWorkstationApp::forget_unused_passwords`] says.
    pub(super) ftp_passwords: std::collections::HashMap<String, FtpPassword>,
    /// Text buffers of the quick-connect forms (network, serial, telnet,
    /// insecure protocols, remote desktop) and the credential draft.
    pub(super) connect: ConnectForms,
    /// The Settings window: open page, search, theme gallery filters, and the
    /// draft forms for custom themes, profiles and snippets.
    pub(super) settings_view: SettingsView,
    /// The command palette (Ctrl+Shift+P): open state, query, highlighted row,
    /// and the command chosen this frame for the next frame to run.
    pub(super) palette: PaletteView,
    /// The SFTP workspace tab: its two file browsers, the path bar, entry
    /// prompts, the remote-follows-terminal setting, and drag, drop and pick
    /// state.
    pub(super) sftp: SftpView,
    /// The Remote files sidebar: multi-selection, inline rename, width cap,
    /// resize drag, toolbar cache, and where to scroll.
    pub(super) sidebar: SidebarView,
    /// The Sessions sidebar and its dialogs: selection, rename, move-to-group,
    /// group edit, pending delete, the new-session wizard, import/export path
    /// and the known-hosts removal prompt.
    pub(super) sessions_view: SessionsView,
    /// Update checks: the one the user asked for (`manual`) and the one run at
    /// launch, with what it found.
    pub(super) updates: UpdateCheck,
    /// What was last applied to egui (UI theme, terminal font), the desktop
    /// facts it was derived from, the logo texture and the cached X11 pointer.
    pub(super) render: RenderCache,
    /// Modal and confirmation state that is not tied to one panel: About,
    /// shortcuts, quit, edit conflicts, credential and certificate prompts,
    /// link opening, end-of-session actions.
    pub(super) dialogs: Dialogs,
    /// Terminal tab view state: search bar, tab rename, the mouse selection
    /// and forwarded press, and clipboard or paste requests waiting for the
    /// next frame.
    pub(super) terminal_view: TerminalView,
    /// Edit-locally support: the private staging folder downloads are opened
    /// from, and the watch that uploads them again when saved.
    pub(super) remote_edit: RemoteEditState,
    /// Remote working-directory probes: which terminal is being asked, the
    /// markers sent, the worker channel results arrive on, and the local
    /// terminal's cwd.
    pub(super) cwd: CwdTracking,
    /// Port forwarding: the supervisor's decisions, the running `ssh -L/-R/-D`
    /// processes, their probes, and the exposure confirmation.
    pub(super) tunnels: Tunnels,
    /// What is written to disk and when: the prefs save deadline, workspace
    /// autosave timing, the last saved layout, the writer thread's busy flag
    /// and the workspace controller.
    pub(super) persistence: Persistence,
    pub(super) recovery: Recovery,
    /// File transfer and listing workers: the browser's transfer queue, the
    /// channels workers report on, directory-load state and the job counter.
    pub(super) transfers: Transfers,
    /// Host-key checks before SSH connects, the worker channel their answers
    /// arrive on, and which OpenSSH control masters this process started.
    pub(super) host_keys: HostKeys,
    /// "Test X11 forwarding" runs and the channel their verdicts arrive on.
    pub(super) x11_tests: X11Tests,
}

impl Default for NativeWorkstationApp {
    fn default() -> Self {
        let prefs = UiPrefs::load();
        Self {
            model: NativeWorkstationModel::default(),
            notices: crate::notices::Notices::default(),
            terminal_tabs: Vec::new(),
            terminals: TerminalStore::default(),
            active_tab: TabView::default(),
            host_stats_poller: None,
            prefs,
            repaint_ctx: None,
            ftp_passwords: std::collections::HashMap::new(),
            connect: Default::default(),
            settings_view: Default::default(),
            palette: Default::default(),
            sftp: Default::default(),
            sidebar: Default::default(),
            sessions_view: Default::default(),
            updates: Default::default(),
            render: Default::default(),
            dialogs: Default::default(),
            terminal_view: Default::default(),
            remote_edit: Default::default(),
            cwd: Default::default(),
            tunnels: Default::default(),
            persistence: Default::default(),
            recovery: Default::default(),
            transfers: Default::default(),
            host_keys: Default::default(),
            x11_tests: Default::default(),
        }
    }
}
