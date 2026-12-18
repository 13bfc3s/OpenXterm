//! When a standalone tunnel is (re)started, and what its status is.
//!
//! A standalone tunnel is a session's port forwards brought up by an `ssh -N`
//! of their own, with no terminal. It is expected
//! to stay up, so when its `ssh` exits it is started again. How soon is the
//! decision this module makes:
//!
//! - **Quick failures back off.** An `ssh` that dies within [`STABLE_AFTER`]
//!   of starting usually will again — a taken local port, a wrong password, a
//!   host that refuses — so each retry waits twice as long as the last, from
//!   two seconds up to [`MAX_RETRY_DELAY`]. Retrying a bad password every two
//!   seconds would also count against the server's limits.
//! - **A drop after a good run reconnects fast.** A tunnel that was up for
//!   longer than that was working; losing it is a network blip, and the
//!   failure history is forgotten.
//! - **Stop wins.** An exit that arrives after Stop was pressed is the kill
//!   that Stop asked for, not a failure to retry.
//!
//! The shell owns the processes and the clock; it reports spawns and exits
//! and asks [`TunnelSupervisor::due_spawns`] what to start.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::sessions::{SessionKind, SessionProfile};

/// A run shorter than this counts as a failure to start.
pub const STABLE_AFTER: Duration = Duration::from_secs(30);
/// The longest wait between retries.
pub const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(2);

/// Where one session's tunnel is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TunnelState {
    /// Not wanted.
    Stopped,
    /// Wanted and not yet handed out: due on the next `due_spawns`.
    Pending,
    /// Wanted, and handed out by `due_spawns`; the shell is starting it.
    Starting,
    /// Its `ssh` is running.
    Running { since: Instant },
    /// Its `ssh` exited and it will be started again at `retry_at`.
    Retrying {
        retry_at: Instant,
        /// The last thing `ssh` said before exiting, if it said anything.
        last_error: Option<String>,
    },
}

#[derive(Clone, Debug)]
struct Tunnel {
    state: TunnelState,
    /// Quick failures in a row, which sets the next delay.
    failures: u32,
    /// The last error `ssh` reported, kept across retries that say nothing.
    last_error: Option<String>,
}

/// Every standalone tunnel, by session name.
#[derive(Clone, Debug, Default)]
pub struct TunnelSupervisor {
    tunnels: BTreeMap<String, Tunnel>,
}

impl TunnelSupervisor {
    /// Want `name`'s tunnel up. Starting a tunnel that is already wanted
    /// changes nothing; starting a stopped one forgets its old failures.
    pub fn start(&mut self, name: &str) {
        let tunnel = self.tunnels.entry(name.to_string()).or_insert(Tunnel {
            state: TunnelState::Stopped,
            failures: 0,
            last_error: None,
        });
        if tunnel.state == TunnelState::Stopped {
            tunnel.failures = 0;
            tunnel.last_error = None;
            tunnel.state = TunnelState::Pending;
        }
    }

    /// Stop wanting `name`'s tunnel. Returns whether a process is running
    /// that the caller should now kill.
    pub fn stop(&mut self, name: &str) -> bool {
        let Some(tunnel) = self.tunnels.get_mut(name) else {
            return false;
        };
        let running = matches!(
            tunnel.state,
            TunnelState::Running { .. } | TunnelState::Starting
        );
        tunnel.state = TunnelState::Stopped;
        running
    }

    /// Stop every tunnel whose session is no longer in `owners` (the saved
    /// sessions that have port forwards): renamed, deleted, or its forwards
    /// removed. Without this a running one kept forwarding under a name
    /// nothing on screen shows, and a wanted one kept retrying for nothing.
    /// Returns the names stopped, with whether each had a process to kill.
    pub fn forget_ownerless(&mut self, owners: &[String]) -> Vec<(String, bool)> {
        let ownerless: Vec<String> = self
            .tunnels
            .iter()
            .filter(|(name, tunnel)| tunnel.state != TunnelState::Stopped && !owners.contains(name))
            .map(|(name, _)| name.clone())
            .collect();
        ownerless
            .into_iter()
            .map(|name| {
                let running = self.stop(&name);
                self.tunnels.remove(&name);
                (name, running)
            })
            .collect()
    }

    /// Sessions whose tunnel should be spawned now. Each is handed out once:
    /// it moves to [`TunnelState::Starting`] until `spawned` or `exited`.
    pub fn due_spawns(&mut self, now: Instant) -> Vec<String> {
        let mut due = Vec::new();
        for (name, tunnel) in &mut self.tunnels {
            let is_due = match tunnel.state {
                TunnelState::Pending => true,
                TunnelState::Retrying { retry_at, .. } => retry_at <= now,
                _ => false,
            };
            if is_due {
                tunnel.state = TunnelState::Starting;
                due.push(name.clone());
            }
        }
        due
    }

    /// `name`'s `ssh` started at `now`.
    pub fn spawned(&mut self, name: &str, now: Instant) {
        if let Some(tunnel) = self.tunnels.get_mut(name) {
            if tunnel.state != TunnelState::Stopped {
                tunnel.state = TunnelState::Running { since: now };
            }
        }
    }

    /// `name`'s `ssh` exited (or failed to spawn) at `now`, saying `error`.
    pub fn exited(&mut self, name: &str, error: Option<String>, now: Instant) {
        let Some(tunnel) = self.tunnels.get_mut(name) else {
            return;
        };
        let ran_for = match tunnel.state {
            TunnelState::Stopped => return,
            TunnelState::Running { since } => now.saturating_duration_since(since),
            TunnelState::Pending | TunnelState::Starting | TunnelState::Retrying { .. } => {
                Duration::ZERO
            }
        };
        if ran_for >= STABLE_AFTER {
            tunnel.failures = 0;
            tunnel.last_error = None;
        }
        if error.is_some() {
            tunnel.last_error = error;
        }
        let delay = retry_delay(tunnel.failures);
        tunnel.failures = tunnel.failures.saturating_add(1);
        tunnel.state = TunnelState::Retrying {
            retry_at: now + delay,
            last_error: tunnel.last_error.clone(),
        };
    }

    pub fn state(&self, name: &str) -> Option<&TunnelState> {
        self.tunnels.get(name).map(|tunnel| &tunnel.state)
    }

    /// When `name`'s tunnel will next be started, if it is waiting to be.
    pub fn next_retry(&self, name: &str) -> Option<Instant> {
        match self.state(name)? {
            TunnelState::Retrying { retry_at, .. } => Some(*retry_at),
            _ => None,
        }
    }

    /// The earliest pending retry, so the caller can schedule a frame for it.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.tunnels
            .values()
            .filter_map(|tunnel| match tunnel.state {
                TunnelState::Retrying { retry_at, .. } => Some(retry_at),
                _ => None,
            })
            .min()
    }

    /// Sessions with a running `ssh`, e.g. to kill on exit.
    pub fn running(&self) -> Vec<String> {
        self.tunnels
            .iter()
            .filter(|(_, tunnel)| {
                matches!(
                    tunnel.state,
                    TunnelState::Running { .. } | TunnelState::Starting
                )
            })
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Whether any tunnel is wanted, running or waiting to retry.
    pub fn any_active(&self) -> bool {
        self.tunnels
            .values()
            .any(|tunnel| tunnel.state != TunnelState::Stopped)
    }
}

/// The sessions whose tunnel should come up when OpenXterm starts: SSH
/// sessions marked for it that still have forwards to bring up, and only
/// loopback ones. A tunnel other computers could use is started by hand
/// from Tunneling, where its exposure is shown and confirmed; see
/// [`tunnels_held_back_at_launch`].
pub fn tunnels_to_start_at_launch(profiles: &[SessionProfile]) -> Vec<String> {
    profiles
        .iter()
        .filter(|profile| marked_for_launch(profile) && launch_exposure(profile).is_none())
        .map(|profile| profile.name.clone())
        .collect()
}

/// Sessions marked to start their tunnel at launch that were not started,
/// because a forward listens beyond this computer, with the first exposure
/// warning for each. Starting one at every launch would expose it without
/// anyone having confirmed that: the session may have been imported, or
/// edited after it was marked.
pub fn tunnels_held_back_at_launch(profiles: &[SessionProfile]) -> Vec<(String, String)> {
    profiles
        .iter()
        .filter(|profile| marked_for_launch(profile))
        .filter_map(|profile| Some((profile.name.clone(), launch_exposure(profile)?)))
        .collect()
}

fn marked_for_launch(profile: &SessionProfile) -> bool {
    profile.start_tunnel_at_launch
        && profile.kind == SessionKind::Ssh
        && !profile.port_forwards.is_empty()
}

fn launch_exposure(profile: &SessionProfile) -> Option<String> {
    profile.port_forwards.iter().find_map(|forward| {
        crate::controllers::port_forwards::exposure_warning(forward, &profile.name)
    })
}

fn retry_delay(failures: u32) -> Duration {
    FIRST_RETRY_DELAY
        .saturating_mul(2_u32.saturating_pow(failures.min(16)))
        .min(MAX_RETRY_DELAY)
}

/// One line describing `state` at `now`, for the tunnel list.
pub fn tunnel_status_text(state: Option<&TunnelState>, now: Instant) -> String {
    match state {
        None | Some(TunnelState::Stopped) => "stopped".into(),
        Some(TunnelState::Pending | TunnelState::Starting) => "starting\u{2026}".into(),
        Some(TunnelState::Running { since }) => {
            format!(
                "up {}",
                short_duration(now.saturating_duration_since(*since))
            )
        }
        Some(TunnelState::Retrying {
            retry_at,
            last_error,
        }) => {
            let wait = short_duration(retry_at.saturating_duration_since(now));
            match last_error {
                Some(error) => format!("down, retrying in {wait}: {error}"),
                None => format!("down, retrying in {wait}"),
            }
        }
    }
}

/// Why a tunnel's `ssh` stopped, in words a person can act on, from the last
/// lines it wrote to stderr (oldest first).
///
/// `ssh` ends a refused forward with "Could not request local forwarding."
/// and puts the reason, such as which port was taken, on the line before; so
/// the most specific line wins over the last one.
pub fn ssh_failure_reason(lines: &[String]) -> Option<String> {
    for line in lines.iter().rev() {
        if line.contains("Address already in use") {
            return Some(match bound_port(line) {
                Some(port) => {
                    format!("port {port} on this computer is already in use by another program")
                }
                None => "a forward's port on this computer is already in use".to_string(),
            });
        }
        if let Some(rest) = line
            .split("remote port forwarding failed for listen port ")
            .nth(1)
        {
            let port = rest.trim().trim_end_matches('.');
            return Some(format!(
                "the server would not listen on port {port} (in use there, or not allowed)"
            ));
        }
        if line.contains("Permission denied") {
            return Some(format!("the server refused the login: {line}"));
        }
        if line.contains("Host key verification failed") {
            return Some("the server's host key could not be verified".to_string());
        }
    }
    lines
        .iter()
        .rev()
        .find(|line| !line.starts_with("Could not request ") && !line.starts_with("Warning:"))
        .or_else(|| lines.last())
        .cloned()
}

/// The port in an `ssh` bind complaint such as
/// `bind [127.0.0.1]:8080: Address already in use`.
fn bound_port(line: &str) -> Option<u16> {
    let before = line.split(": Address already in use").next()?;
    before.rsplit(':').next()?.trim().parse().ok()
}

fn short_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    }
}
