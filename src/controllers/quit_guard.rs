//! Whether quitting needs a second look, and what to say if it does.
//!
//! Quitting ends every connection OpenXterm holds: shared SSH connections are
//! closed on exit rather than left to linger, tunnels belong to the window,
//! and a transfer in flight is cut off part-way. That is the right default for
//! security, which is exactly why a stray Ctrl+Shift+Q or a click on the
//! window's close button should not do it silently. An idle window with only
//! local shells quits at once; one holding remote work asks first, saying what
//! will end.

/// What is still running when a quit is requested.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuitActivity {
    /// Remote terminals (SSH, SFTP, telnet, serial, ...) whose process is
    /// still running.
    pub connections: usize,
    /// Port-forwarding tunnels still up.
    pub tunnels: usize,
    /// File transfers queued or in progress.
    pub transfers: usize,
    /// Remote files edited locally and not uploaded since: quitting removes
    /// the local copies, so these edits would be lost outright.
    pub unsaved_edits: usize,
}

impl QuitActivity {
    /// Nothing that quitting would cut off.
    pub fn is_idle(&self) -> bool {
        self.connections == 0 && self.tunnels == 0 && self.transfers == 0 && self.unsaved_edits == 0
    }
}

/// The confirmation to show before quitting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuitPrompt {
    /// One line saying what quitting does, e.g. "Quit and disconnect 2 sessions?".
    pub headline: String,
    /// What will end, one line per kind of activity, in order of how much the
    /// user would lose.
    pub consequences: Vec<String>,
}

/// The confirmation a quit needs, or `None` to quit at once: when nothing is
/// running, or when the user turned the question off (`ask` false).
pub fn quit_prompt(activity: QuitActivity, ask: bool) -> Option<QuitPrompt> {
    if !ask || activity.is_idle() {
        return None;
    }
    let mut consequences = Vec::new();
    if activity.unsaved_edits > 0 {
        consequences.push(format!(
            "{} not uploaded; the changes will be lost",
            count(
                activity.unsaved_edits,
                "edited remote file is",
                "edited remote files are"
            )
        ));
    }
    if activity.transfers > 0 {
        consequences.push(format!(
            "{} will be cancelled",
            count(activity.transfers, "file transfer", "file transfers")
        ));
    }
    if activity.connections > 0 {
        consequences.push(format!(
            "{} will be disconnected",
            count(activity.connections, "remote session", "remote sessions")
        ));
    }
    if activity.tunnels > 0 {
        consequences.push(format!(
            "{} will close",
            count(
                activity.tunnels,
                "port-forwarding tunnel",
                "port-forwarding tunnels"
            )
        ));
    }
    let headline = if activity.connections > 0 {
        "Quit OpenXterm and disconnect?".to_string()
    } else {
        "Quit OpenXterm?".to_string()
    };
    Some(QuitPrompt {
        headline,
        consequences,
    })
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}
