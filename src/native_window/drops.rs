//! Drag payloads, drop actions and cwd follow targets.

use super::*;

/// Where a running transfer's progress is read from.
pub(super) enum TransferSample {
    /// A download: the local file being written.
    Grows(std::path::PathBuf),
    /// An upload: the local file sftp is reading.
    ReadBy(std::path::PathBuf),
    /// A whole-folder upload: whichever file under the folder sftp is
    /// reading, added to the files it has finished.
    TreeReadBy(
        std::path::PathBuf,
        crate::controllers::file_transfer::TreeProgress,
    ),
}

/// A file being dragged between the local and the remote pane.
///
/// Carries the side it came from rather than letting the drop site infer it: a
/// drop back into the pane it started in has to be a no-op, and "did this cross
/// over" is not something the destination can work out from a path alone - both
/// sides speak in absolute paths that can look identical.
#[derive(Clone, Debug)]
pub struct FileDragPayload {
    /// True when the drag started in the remote listing.
    pub from_remote: bool,
    /// The entry's full path on its own side.
    pub path: std::path::PathBuf,
    /// Other selected entries dragged along with it.
    pub more: Vec<std::path::PathBuf>,
}

impl FileDragPayload {
    /// Every entry the drag carries.
    pub fn paths(&self) -> impl Iterator<Item = &std::path::PathBuf> {
        std::iter::once(&self.path).chain(&self.more)
    }
}

/// What a drop of `payload` onto a pane should do.
///
/// Split out so the rule is stated once and tested, rather than living twice in
/// two `if` chains that could drift apart.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileDropAction {
    /// Upload the dragged local entry into the remote directory.
    Upload,
    /// Download the dragged remote entry into the local directory.
    Download,
    /// Nothing: the drag landed back on the side it came from.
    None,
}

/// Decide what dropping onto a pane means.
pub fn file_drop_action(from_remote: bool, onto_remote: bool) -> FileDropAction {
    match (from_remote, onto_remote) {
        (false, true) => FileDropAction::Upload,
        (true, false) => FileDropAction::Download,
        // Dropping a row back into its own pane is a gesture that finished
        // where it started, not a request to copy something onto itself.
        _ => FileDropAction::None,
    }
}

/// Which file browser, if any, a working directory reported by a pane should
/// move.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CwdFollowTarget {
    /// Move the remote browser bound to this session.
    Remote(String),
    /// Move the local browser.
    Local(String),
    /// The report belongs to neither browser; leave both where they are.
    Ignore,
}

/// Decide whether a working directory a pane reported through OSC 7 should move a
/// file browser, and which one.
///
/// The two ways this can go wrong are opposites, and both are silent - a browser
/// that quietly jumps to a path on the wrong machine looks exactly like one that
/// worked. So the rules are deliberately asymmetric:
///
/// - A **session** pane runs `ssh`, so every directory it reports is on the far
///   end. The reported *authority* is ignored on purpose: a remote host's own
///   `hostname` is routinely not the name you connected to, so comparing the two
///   would refuse the common case. What is checked instead is that the browser on
///   screen is bound to the same session - and [`FileBrowser::go_to`] verifies the
///   path by listing it, so a wrong one leaves the browser where it was.
/// - A **local** pane may have had `ssh` typed into it by hand, after which it
///   reports paths on another machine. There is no authority worth trusting there
///   either, so the path is verified by *existence*: if it is not a directory on
///   this machine, it is not this machine's path and the local browser stays put.
///   Cheaper and more honest than comparing a hostname the shell chose.
///
/// `local_dir_exists` is a parameter rather than a call to `std::fs` so the
/// decision stays pure and testable.
pub fn cwd_follow_target(
    origin: Option<&crate::workspace_state::TabOrigin>,
    bound_remote_session: Option<&str>,
    reported_path: &str,
    local_dir_exists: impl Fn(&str) -> bool,
) -> CwdFollowTarget {
    use crate::workspace_state::TabOrigin;

    match origin {
        Some(TabOrigin::Session { name }) | Some(TabOrigin::Sftp { name }) => {
            if bound_remote_session == Some(name.as_str()) {
                CwdFollowTarget::Remote(reported_path.to_string())
            } else {
                // The pane belongs to a session, but the browser on screen
                // belongs to a different one. Moving it would show this
                // session's path against that session's filesystem.
                CwdFollowTarget::Ignore
            }
        }
        Some(TabOrigin::Local { .. }) if local_dir_exists(reported_path) => {
            CwdFollowTarget::Local(reported_path.to_string())
        }
        Some(TabOrigin::Local { .. }) => CwdFollowTarget::Ignore,
        // A pane with no restorable origin is a network tool or an editor, not a
        // shell whose directory means anything to a file browser.
        None => CwdFollowTarget::Ignore,
    }
}

pub fn bind_browser_operation_session(
    operation: &mut SftpOperationDraft,
    browser_session: Option<&str>,
    provenance: Option<FileBrowserProvenance>,
) -> bool {
    let Some(session_name) = remote_file_drop_session(browser_session, provenance) else {
        return false;
    };
    operation.session_name = session_name.to_string();
    true
}

pub fn browser_operation_matches(
    operation: &SftpOperationDraft,
    browser_session: Option<&str>,
    provenance: Option<FileBrowserProvenance>,
) -> bool {
    remote_file_drop_session(browser_session, provenance) == Some(operation.session_name.as_str())
}

/// Apply an activity-rail click. Clicking the selected item toggles the
/// contextual sidebar while preserving its mode for a rail-accessible reopen.
pub fn sidebar_rail_click(
    selected: SidebarMode,
    collapsed: bool,
    clicked: SidebarMode,
) -> (SidebarMode, bool) {
    if selected == clicked {
        (selected, !collapsed)
    } else {
        (clicked, false)
    }
}

/// Ctrl+K always exposes the Sessions quick-connect field before requesting focus.
pub fn quick_connect_sidebar_layout(
    selected: SidebarMode,
    collapsed: bool,
    requested: bool,
) -> (SidebarMode, bool) {
    if requested {
        (SidebarMode::Sessions, false)
    } else {
        (selected, collapsed)
    }
}

/// Return a bounded width when a resize should be persisted. During a drag,
/// writes are spaced by a meaningful delta; the final smaller delta is saved
/// once the interaction settles.
pub fn sidebar_width_to_persist(
    last_persisted: f32,
    sampled: f32,
    was_resizing: bool,
    is_resizing: bool,
) -> Option<f32> {
    const MEANINGFUL_DELTA: f32 = 8.0;

    let sampled = sampled.clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
    let delta = (sampled - last_persisted).abs();
    let settled = was_resizing && !is_resizing;
    ((is_resizing && delta >= MEANINGFUL_DELTA) || (settled && delta > f32::EPSILON))
        .then_some(sampled)
}

pub fn contextual_sidebar_visible_for_drop(
    active_terminal: bool,
    sidebar_mode: SidebarMode,
    sidebar_collapsed: bool,
) -> bool {
    active_terminal && sidebar_mode == SidebarMode::RemoteFiles && !sidebar_collapsed
}

pub fn accepts_remote_file_drop(
    workspace_browser_visible: bool,
    contextual_sidebar_visible: bool,
    contextual_session: Option<&str>,
    browser_session: Option<&str>,
    provenance: Option<FileBrowserProvenance>,
) -> bool {
    let Some(browser_session) = remote_file_drop_session(browser_session, provenance) else {
        return false;
    };
    workspace_browser_visible
        || (contextual_sidebar_visible
            && contextual_session.is_some_and(|session_name| session_name == browser_session))
}

pub fn select_sftp_browser_entry(
    browser: &mut FileBrowser,
    draft: &mut SftpOperationDraft,
    name: &str,
) -> std::io::Result<()> {
    browser.select_entry(name)?;
    draft.apply_browser_selection(browser);
    Ok(())
}
