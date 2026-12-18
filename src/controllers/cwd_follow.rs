//! When the remote file browser moves to follow a terminal's directory.
//!
//! A shell reports its directory on every prompt, so most reports repeat the
//! last one. Only a change moves the browser. Someone browsing elsewhere keeps
//! the pane until the shell next changes directory, which is what
//! "follow terminal folder" should mean. An earlier rule stopped following for
//! good on the first click in the pane, and since clicking in the pane is
//! most of what the pane is for, following was nearly always off.
//!
//! Each move is a directory listing, and each listing spawns an `sftp`
//! process, so moves are spaced at least [`FOLLOW_INTERVAL`] apart. A change
//! that arrives inside that gap waits for it rather than being dropped, so the
//! pane always ends up where the shell last was.

use std::time::{Duration, Instant};

/// The shortest gap between two follow-driven moves.
///
/// Long enough that a shell changing directory on every prompt cannot turn
/// the follower into a process spawner, short enough that a person typing
/// `cd` sees the pane move with them.
pub const FOLLOW_INTERVAL: Duration = Duration::from_millis(400);

/// The bound session's reported directory and the move it is owed.
#[derive(Clone, Debug, Default)]
pub struct CwdFollow {
    last_reported: Option<String>,
    pending: Option<String>,
    next_allowed: Option<Instant>,
}

impl CwdFollow {
    /// The shell reported `path`. Queues a move when it differs from the last
    /// report; a repeat changes nothing.
    pub fn report(&mut self, path: &str) {
        if self.last_reported.as_deref() == Some(path) {
            return;
        }
        self.last_reported = Some(path.to_string());
        self.pending = Some(path.to_string());
    }

    /// The directory to move to now, if a move is owed and the interval since
    /// the last one has passed.
    pub fn take_due(&mut self, now: Instant) -> Option<String> {
        if self.next_allowed.is_some_and(|at| now < at) {
            return None;
        }
        let path = self.pending.take()?;
        self.next_allowed = Some(now + FOLLOW_INTERVAL);
        Some(path)
    }

    /// When a waiting move becomes due, so a frame can be scheduled for it.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending.as_ref().and(self.next_allowed)
    }

    /// The directory the shell last reported, moved to or not.
    pub fn last_reported(&self) -> Option<&str> {
        self.last_reported.as_deref()
    }

    /// Start over for a newly connected browser. `here` is a directory
    /// already known to be the shell's, when there is one.
    pub fn reset(&mut self, here: Option<&str>) {
        self.last_reported = here.map(str::to_owned);
        self.pending = None;
    }
}
