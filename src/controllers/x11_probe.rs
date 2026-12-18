//! What a "Test X11 forwarding" run found, as one plain finding.
//!
//! The probe ([`crate::ssh::SshCommand::x11_probe_argv`]) connects with
//! forwarding on and prints the server's `DISPLAY` and whether it has
//! `xauth`. Forwarding fails in three common places, and each has a
//! different fix: this machine has no display to forward, the server has no
//! `xauth` to set one up, or the server refuses forwarding outright.

use crate::ssh::{X11_PROBE_DISPLAY, X11_PROBE_XAUTH};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum X11Verdict {
    /// Forwarding works; the server's `DISPLAY`.
    Works(String),
    /// This machine has no `DISPLAY`, so ssh never asks to forward.
    NoLocalDisplay,
    /// The server has no `xauth`, which sshd needs to forward X11.
    NoXauth,
    /// The server answered but set no `DISPLAY`: forwarding is off there.
    ServerRefuses,
    /// The session would have to ask for a password or passphrase.
    NeedsLogin,
    /// The connection itself failed; ssh's last error line.
    CouldNotConnect(String),
}

impl X11Verdict {
    /// Whether this is the good outcome.
    pub fn works(&self) -> bool {
        matches!(self, X11Verdict::Works(_))
    }

    /// One sentence for the user: what is wrong and what to do.
    pub fn message(&self, session: &str) -> String {
        match self {
            X11Verdict::Works(display) => {
                format!("X11 forwarding to '{session}' works: the server set DISPLAY={display}.")
            }
            X11Verdict::NoLocalDisplay => "X11 forwarding can't work from here: this desktop \
                 has no X display (DISPLAY is not set). Start OpenXterm from an X11 or XWayland \
                 session."
                .to_string(),
            X11Verdict::NoXauth => format!(
                "'{session}' has no xauth, so its SSH server can't set up X11 forwarding. \
                 Install xauth there (the package is usually called xauth)."
            ),
            X11Verdict::ServerRefuses => format!(
                "'{session}' refused X11 forwarding. Set \"X11Forwarding yes\" in the server's \
                 /etc/ssh/sshd_config and restart sshd."
            ),
            X11Verdict::NeedsLogin => format!(
                "Couldn't test X11 on '{session}' without a password prompt. Connect the \
                 session first, then test again."
            ),
            X11Verdict::CouldNotConnect(error) => {
                format!("Couldn't reach '{session}' to test X11 forwarding: {error}")
            }
        }
    }
}

/// Read a finished probe. `local_display` is this process's `DISPLAY`.
pub fn verdict(local_display: Option<&str>, stdout: &str, stderr: &str) -> X11Verdict {
    if local_display.is_none_or(|display| display.trim().is_empty()) {
        return X11Verdict::NoLocalDisplay;
    }
    let marked = |prefix: &str| {
        stdout
            .lines()
            .find_map(|line| line.trim_end().strip_prefix(prefix))
            .map(str::trim)
    };
    let (Some(display), Some(xauth)) = (marked(X11_PROBE_DISPLAY), marked(X11_PROBE_XAUTH)) else {
        let lowered = stderr.to_lowercase();
        if lowered.contains("permission denied")
            || lowered.contains("passphrase")
            || lowered.contains("password")
        {
            return X11Verdict::NeedsLogin;
        }
        let last = stderr
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or("ssh exited without an answer");
        return X11Verdict::CouldNotConnect(last.to_string());
    };
    if xauth != "yes" {
        X11Verdict::NoXauth
    } else if display.is_empty() {
        X11Verdict::ServerRefuses
    } else {
        X11Verdict::Works(display.to_string())
    }
}
