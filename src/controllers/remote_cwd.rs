//! Following a remote shell's directory when the shell does not say where it
//! is.
//!
//! A shell that emits OSC 7 tells the file browser its directory on every
//! prompt, and nothing here is needed. Many do not: a stock `sh`, BusyBox, a
//! router or appliance, a root shell reached with `sudo -i`. For those the
//! directory is read from the remote `/proc` instead, by a small probe sent over the session's
//! shared SSH connection ([`crate::ssh::SshCommand::cwd_probe_argv`]).
//!
//! Rather than guessing which shell is the session's by matching start
//! times, this is exact. Every channel of one SSH connection is served by
//! the same `sshd` process, so the probe walks up to its own `sshd` and lists
//! that process's children that have a terminal: the shells of this
//! connection, and no one else's. Several tabs to the same host share the
//! connection, so each tab also carries a marker variable
//! ([`crate::control_master::TAB_MARKER_VAR`]) and the probe reports it.
//!
//! This module decides when to probe and which reported shell is the tab's.
//! Probing happens shortly after the user presses Enter, the one moment a
//! directory can have changed, and never for a terminal whose shell has
//! reported OSC 7, which already answers the question for free.

use std::collections::HashSet;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// How long after Enter to look: long enough for a `cd` to have run.
pub const PROBE_DELAY: Duration = Duration::from_millis(300);

/// When each terminal's directory should be probed.
#[derive(Clone, Debug)]
pub struct CwdProbes<K> {
    due: Option<(K, Instant)>,
    in_flight: bool,
    /// Terminals whose shell reports its own directory.
    reporting: HashSet<K>,
}

impl<K> Default for CwdProbes<K> {
    fn default() -> Self {
        Self {
            due: None,
            in_flight: false,
            reporting: HashSet::new(),
        }
    }
}

impl<K: Clone + Eq + Hash> CwdProbes<K> {
    /// The user pressed Enter in `key`'s terminal at `now`. Only the latest
    /// terminal is remembered: the browser follows the one in use.
    pub fn command_entered(&mut self, key: K, now: Instant) {
        if !self.reporting.contains(&key) {
            self.due = Some((key, now + PROBE_DELAY));
        }
    }

    /// `key`'s shell reported its directory itself; it is never probed.
    pub fn shell_reports_cwd(&mut self, key: K) {
        if self.due.as_ref().is_some_and(|(due, _)| *due == key) {
            self.due = None;
        }
        self.reporting.insert(key);
    }

    /// The terminal to probe now, if one is due and no probe is running. It
    /// stays running until [`Self::finished`].
    pub fn take_due(&mut self, now: Instant) -> Option<K> {
        if self.in_flight {
            return None;
        }
        match &self.due {
            Some((_, at)) if *at <= now => {
                let (key, _) = self.due.take()?;
                self.in_flight = true;
                Some(key)
            }
            _ => None,
        }
    }

    /// The running probe ended, whatever it found.
    pub fn finished(&mut self) {
        self.in_flight = false;
    }

    /// When the next probe is due, so a frame can be scheduled for it.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.due.as_ref().map(|(_, at)| *at)
    }

    /// `key`'s terminal is gone.
    pub fn forget(&mut self, key: &K) {
        self.reporting.remove(key);
        if self.due.as_ref().is_some_and(|(due, _)| due == key) {
            self.due = None;
        }
    }
}

/// One shell the probe found on the connection.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Candidate<'a> {
    marker: Option<&'a str>,
    tty: &'a str,
    cwd: &'a str,
}

/// The directory of the tab marked `marker`, from the probe's output.
///
/// The output is one `OXCWD <marker or -> <tty> <cwd>` line per shell on the
/// connection, tab-separated, and an `OXNEWEST <tty>` line naming the
/// terminal used most recently. A shell carrying `marker` is the answer.
/// Without markers — a server that does not accept the variable — a lone
/// shell is the answer, and among several the most recently used one, which
/// is the one the user just pressed Enter in. When shells do carry markers
/// but none is this tab's, the tab is not on this connection and nothing is
/// returned.
pub fn pick_probe_cwd(output: &str, marker: Option<&str>) -> Option<String> {
    let mut candidates = Vec::new();
    let mut newest = None;
    for line in output.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["OXCWD", tab, tty, cwd] => candidates.push(Candidate {
                marker: (*tab != "-").then_some(*tab),
                tty,
                cwd,
            }),
            ["OXNEWEST", tty] => newest = Some(*tty),
            _ => {}
        }
    }
    let chosen = if let Some(found) =
        marker.and_then(|marker| candidates.iter().find(|c| c.marker == Some(marker)))
    {
        found
    } else if candidates.iter().any(|c| c.marker.is_some()) {
        return None;
    } else if let [only] = candidates.as_slice() {
        only
    } else {
        candidates.iter().find(|c| Some(c.tty) == newest)?
    };
    let cwd = chosen.cwd;
    (cwd.starts_with('/') && !cwd.chars().any(char::is_control)).then(|| cwd.to_string())
}
