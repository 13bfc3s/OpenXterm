//! Remote working-directory probes: which terminal is being asked, the markers
//! sent, the worker channel results arrive on, and the local terminal's cwd.

use super::*;

pub(super) struct CwdTracking {
    /// When to read a session shell's directory from the remote `/proc`.
    pub(super) probes: crate::controllers::remote_cwd::CwdProbes<TerminalId>,
    /// Each SSH session tab's marker, as its shell sees it in
    /// [`crate::control_master::TAB_MARKER_VAR`].
    pub(super) markers: std::collections::HashMap<TerminalId, String>,
    pub(super) next_marker: u64,
    /// Finished probes: the terminal, and the probe's output.
    pub(super) probe_sender: std::sync::mpsc::Sender<(TerminalId, Option<String>)>,
    pub(super) probe_results: std::sync::mpsc::Receiver<(TerminalId, Option<String>)>,
    /// The directory a local shell last reported, so the local pane moves only
    /// when it changes, by the same rule as [`Self::remote_follow`].
    pub(super) local_terminal: Option<String>,
}

impl Default for CwdTracking {
    fn default() -> Self {
        let (cwd_probe_sender, cwd_probe_results) = std::sync::mpsc::channel();
        Self {
            probes: Default::default(),
            markers: Default::default(),
            next_marker: 1,
            probe_sender: cwd_probe_sender,
            probe_results: cwd_probe_results,
            local_terminal: None,
        }
    }
}
