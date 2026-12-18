//! The shell's user-facing notice log.
//!
//! This replaces a single `last_error: Option<String>` that was written from
//! around a hundred places and cleared from thirty. Background threads and
//! foreground actions all wrote the same slot, so a transfer failure arriving
//! from a worker overwrote a host-key warning the user had not read, and the
//! next successful action erased both. There was no history, no severity, and
//! no way to tell a warning from a failure.
//!
//! Acknowledging rather than deleting is the point. The thirty-odd sites that
//! used to assign `None` meant "this operation succeeded, the old message is
//! stale" — which is true of what should be *shown*, and not a reason to
//! destroy what happened. So [`Notices::acknowledge_all`] hides entries and
//! keeps them, and the newest unacknowledged one is what the status bar draws.

use std::collections::VecDeque;

/// How a notice should read to the user.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Severity {
    /// Something failed and the user's action did not happen.
    Error,
    /// Something is wrong but the action continued.
    Warning,
    /// Worth saying, nothing wrong.
    Info,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice {
    severity: Severity,
    message: String,
    acknowledged: bool,
    /// How many times this same message arrived in a row. A poll that fails
    /// every tick should read as one problem, not four hundred.
    repeats: usize,
}

impl Notice {
    pub fn severity(&self) -> Severity {
        self.severity
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn repeats(&self) -> usize {
        self.repeats
    }

    pub fn acknowledged(&self) -> bool {
        self.acknowledged
    }

    /// The message as the user should see it, noting repetition.
    pub fn display(&self) -> String {
        if self.repeats > 1 {
            format!("{} ({}\u{00d7})", self.message, self.repeats)
        } else {
            self.message.clone()
        }
    }
}

/// A bounded history of notices, newest last.
#[derive(Clone, Debug)]
pub struct Notices {
    entries: VecDeque<Notice>,
    capacity: usize,
}

impl Default for Notices {
    fn default() -> Self {
        Self::with_capacity(64)
    }
}

impl Notices {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&mut self, severity: Severity, message: impl Into<String>) {
        let message = message.into();
        // The SFTP follower and the transfer poller can fail on every tick.
        // Collapsing an immediate repeat keeps one problem reading as one
        // problem, and keeps it unacknowledged so it stays visible.
        if let Some(last) = self.entries.back_mut() {
            if last.severity == severity && last.message == message {
                last.repeats += 1;
                last.acknowledged = false;
                let repeats = last.repeats;
                // Recording every repeat would let a failing 400ms poll fill
                // the log and roll away the context that explains it. Powers
                // of two still show that something is persisting, in a handful
                // of lines rather than thousands.
                if repeats.is_power_of_two() {
                    Self::log(severity, &message, repeats);
                }
                return;
            }
        }
        Self::log(severity, &message, 1);
        self.entries.push_back(Notice {
            severity,
            message,
            acknowledged: false,
            repeats: 1,
        });
        while self.entries.len() > self.capacity {
            self.entries.pop_front();
        }
    }

    /// Every notice also reaches the diagnostics log.
    ///
    /// Done here rather than at the call sites deliberately: there are more
    /// than ninety of them, and a rule that has to be remembered ninety times
    /// is a rule that will be missed. The notice log is what the user sees now;
    /// the diagnostics log is what survives to be attached to a bug report.
    fn log(severity: Severity, message: &str, repeats: usize) {
        use crate::logging::{record, Level};

        let level = match severity {
            Severity::Error => Level::Error,
            Severity::Warning => Level::Warn,
            Severity::Info => Level::Info,
        };
        if repeats > 1 {
            let count = repeats.to_string();
            record(level, None, message, &[("repeat", &count)]);
        } else {
            record(level, None, message, &[]);
        }
    }

    pub fn error(&mut self, message: impl Into<String>) {
        self.push(Severity::Error, message);
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.push(Severity::Warning, message);
    }

    pub fn info(&mut self, message: impl Into<String>) {
        self.push(Severity::Info, message);
    }

    /// The newest notice the user has not dismissed, which is what the status
    /// bar shows.
    pub fn current(&self) -> Option<&Notice> {
        self.entries
            .iter()
            .rev()
            .find(|notice| !notice.acknowledged)
    }

    /// The newest unacknowledged message, for the many call sites that only
    /// want text.
    pub fn current_message(&self) -> Option<String> {
        self.current().map(Notice::display)
    }

    /// Stop showing what is on screen, without forgetting it happened.
    pub fn acknowledge_all(&mut self) {
        for notice in &mut self.entries {
            notice.acknowledged = true;
        }
    }

    /// Forget everything. For a genuine reset, not for "the last action
    /// worked".
    pub fn forget_all(&mut self) {
        self.entries.clear();
    }

    /// Whether anything is currently being shown.
    pub fn is_quiet(&self) -> bool {
        self.current().is_none()
    }

    /// Every notice, oldest first, acknowledged or not.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Notice> {
        self.entries.iter()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The defect this exists for: one slot meant a background failure
    /// overwrote an unread warning and the next success erased both.
    #[test]
    fn a_later_failure_does_not_erase_an_earlier_one() {
        let mut notices = Notices::default();
        notices.warn("REMOTE HOST IDENTIFICATION HAS CHANGED for app");
        notices.error("upload failed: connection reset");

        assert_eq!(notices.len(), 2, "both should be kept");
        assert_eq!(
            notices.current().map(Notice::message),
            Some("upload failed: connection reset"),
            "the newest is shown"
        );
        assert!(
            notices
                .iter()
                .any(|notice| notice.message().contains("IDENTIFICATION HAS CHANGED")),
            "the earlier warning is still recoverable"
        );
    }

    /// A success used to assign `None` and destroy the history. It now stops
    /// showing without forgetting.
    #[test]
    fn acknowledging_hides_without_forgetting() {
        let mut notices = Notices::default();
        notices.error("listing failed");
        assert!(!notices.is_quiet());

        notices.acknowledge_all();
        assert!(
            notices.is_quiet(),
            "nothing should be shown after a success"
        );
        assert!(notices.current().is_none());
        assert_eq!(notices.len(), 1, "but it still happened");
    }

    /// The SFTP follower polls every 400ms. A failing poll should read as one
    /// problem.
    #[test]
    fn an_immediate_repeat_collapses_and_counts() {
        let mut notices = Notices::default();
        for _ in 0..5 {
            notices.error("could not list /srv/app");
        }
        assert_eq!(notices.len(), 1, "one problem, one entry");
        let current = notices.current().expect("still showing");
        assert_eq!(current.repeats(), 5);
        assert_eq!(current.display(), "could not list /srv/app (5\u{00d7})");
    }

    /// A repeat after an acknowledgement has to become visible again, or a
    /// recurring failure would be silently swallowed.
    #[test]
    fn a_repeat_after_acknowledgement_shows_again() {
        let mut notices = Notices::default();
        notices.error("could not list /srv/app");
        notices.acknowledge_all();
        assert!(notices.is_quiet());

        notices.error("could not list /srv/app");
        assert!(!notices.is_quiet(), "the recurrence must be shown");
        assert_eq!(notices.len(), 1);
        assert_eq!(notices.current().expect("shown").repeats(), 2);
    }

    /// A different message must not be collapsed into the previous one.
    #[test]
    fn a_different_message_is_its_own_notice() {
        let mut notices = Notices::default();
        notices.error("first");
        notices.error("second");
        notices.error("first");
        assert_eq!(notices.len(), 3);
    }

    #[test]
    fn the_history_is_bounded_and_drops_the_oldest() {
        let mut notices = Notices::with_capacity(3);
        for index in 0..6 {
            notices.error(format!("failure {index}"));
        }
        assert_eq!(notices.len(), 3);
        let kept: Vec<&str> = notices.iter().map(Notice::message).collect();
        assert_eq!(kept, vec!["failure 3", "failure 4", "failure 5"]);
    }

    #[test]
    fn severity_is_carried_rather_than_inferred() {
        let mut notices = Notices::default();
        notices.info("connected");
        assert_eq!(
            notices.current().map(Notice::severity),
            Some(Severity::Info)
        );
        notices.warn("host key is new");
        assert_eq!(
            notices.current().map(Notice::severity),
            Some(Severity::Warning)
        );
        notices.error("transfer failed");
        assert_eq!(
            notices.current().map(Notice::severity),
            Some(Severity::Error)
        );
    }
}
