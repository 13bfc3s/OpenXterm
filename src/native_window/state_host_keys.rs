//! Host-key checks before SSH connects, the worker channel their answers
//! arrive on, and which OpenSSH control masters this process started.

use super::*;

pub(super) struct HostKeys {
    pub(super) checks: crate::controllers::ssh_launch::HostKeyCheckController<HostKeyCheckOutcome>,
    pub(super) sender: std::sync::mpsc::Sender<(
        crate::controllers::ssh_launch::HostKeyCheckId,
        Result<HostKeyCheckOutcome, String>,
    )>,
    pub(super) events: std::sync::mpsc::Receiver<(
        crate::controllers::ssh_launch::HostKeyCheckId,
        Result<HostKeyCheckOutcome, String>,
    )>,
    /// Control socket paths a master has already been started for.
    ///
    /// Starting one is not idempotent, so this is a guard rather than a cache.
    pub(super) control_masters_started: std::collections::HashSet<String>,
}

impl Default for HostKeys {
    fn default() -> Self {
        let (hostkey_sender, hostkey_events) = std::sync::mpsc::channel();
        Self {
            checks: crate::controllers::ssh_launch::HostKeyCheckController::default(),
            sender: hostkey_sender,
            events: hostkey_events,
            control_masters_started: std::collections::HashSet::new(),
        }
    }
}
