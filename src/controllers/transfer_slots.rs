//! How many file transfers may run at once, and which failures are worth a
//! retry.
//!
//! Every transfer is an `sftp` process and an SSH session of its own, and the
//! shell used to start one the moment it was asked: dragging fifty files
//! started fifty. [`TransferSlots`] decides whether one more may start for a
//! session; the shell waits for a slot and gives it back when the job ends.
//! Quick operations (rename, delete, new folder) take no slot.

use std::collections::HashMap;

use crate::sftp::{ConflictPolicy, FileOperationPlan};

/// Transfers that may run at once for one session, unless the user sets
/// another number.
pub const DEFAULT_PER_SESSION: usize = 3;
/// The most the preference allows: past this, a host tends to refuse new
/// sessions (`MaxStartups`) rather than go faster.
pub const MAX_PER_SESSION: usize = 8;

/// How many retries a transient failure gets, and how long to wait before
/// each one.
pub const RETRY_DELAYS_SECONDS: [u64; 2] = [2, 5];

/// Running transfers per session, against a per-session limit.
#[derive(Debug)]
pub struct TransferSlots {
    per_session: usize,
    running: HashMap<String, usize>,
}

impl Default for TransferSlots {
    fn default() -> Self {
        Self::new(DEFAULT_PER_SESSION)
    }
}

impl TransferSlots {
    pub fn new(per_session: usize) -> Self {
        Self {
            per_session: per_session.clamp(1, MAX_PER_SESSION),
            running: HashMap::new(),
        }
    }

    /// Change the limit. Transfers already running keep going; a lower
    /// limit only holds back the next ones.
    pub fn set_limit(&mut self, per_session: usize) {
        self.per_session = per_session.clamp(1, MAX_PER_SESSION);
    }

    pub fn limit(&self) -> usize {
        self.per_session
    }

    /// Take a slot for `session` if one is free.
    pub fn try_acquire(&mut self, session: &str) -> bool {
        let running = self.running.entry(session.to_string()).or_default();
        if *running >= self.per_session {
            return false;
        }
        *running += 1;
        true
    }

    /// Give back a slot taken with [`Self::try_acquire`].
    pub fn release(&mut self, session: &str) {
        if let Some(running) = self.running.get_mut(session) {
            *running = running.saturating_sub(1);
            if *running == 0 {
                self.running.remove(session);
            }
        }
    }

    pub fn running(&self, session: &str) -> usize {
        self.running.get(session).copied().unwrap_or(0)
    }
}

/// Whether `plan` waits for a transfer slot: uploads and downloads do; quick
/// server-side operations run at once.
pub fn needs_slot(plan: &FileOperationPlan) -> bool {
    matches!(
        plan,
        FileOperationPlan::Upload { .. } | FileOperationPlan::Download { .. }
    )
}

/// Whether a failure is the connection's rather than the file's: worth trying
/// again. Permission, missing files, full disks and host-key failures are
/// not: a retry would fail the same way.
pub fn is_transient_failure(error: &str) -> bool {
    let lowered = error.to_ascii_lowercase();
    let permanent = [
        "permission denied",
        "no such file",
        "not found",
        "no space left",
        "disk quota",
        "host key verification failed",
        "already exists",
    ];
    if permanent.iter().any(|needle| lowered.contains(needle)) {
        return false;
    }
    [
        "connection closed",
        "connection reset",
        "connection refused",
        "connection timed out",
        "timed out",
        "broken pipe",
        "sigpipe",
        "closed by remote host",
        "network is unreachable",
        "no route to host",
        "kex_exchange_identification",
    ]
    .iter()
    .any(|needle| lowered.contains(needle))
}

/// Whether running `plan` again after a partial attempt is safe: only a
/// transfer that overwrites or resumes its destination. One that refuses an
/// existing destination would refuse the partial file its own first attempt
/// left, and report a conflict the user never caused.
pub fn retry_is_safe(plan: &FileOperationPlan) -> bool {
    match plan {
        FileOperationPlan::Upload {
            conflict_policy, ..
        }
        | FileOperationPlan::Download {
            conflict_policy, ..
        } => matches!(
            conflict_policy,
            ConflictPolicy::Overwrite | ConflictPolicy::Resume
        ),
        _ => false,
    }
}

/// The wait before retry number `attempt` (0 for the first retry), or `None`
/// when the retries are used up or the failure does not deserve one.
pub fn retry_delay(plan: &FileOperationPlan, error: &str, attempt: usize) -> Option<u64> {
    if !retry_is_safe(plan) || !is_transient_failure(error) {
        return None;
    }
    RETRY_DELAYS_SECONDS.get(attempt).copied()
}
