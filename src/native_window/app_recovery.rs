//! Fetching the key persistent shells are saved with.

use super::*;
use crate::persistent_shell;
use std::time::Duration;

/// How long the window may stand still for the keyring. One that is unlocked
/// answers in a fraction of this.
const KEYRING_PATIENCE: Duration = Duration::from_millis(300);

impl NativeWorkstationApp {
    /// Fit the saved layout to the shells that are running, and bring it back
    /// when it holds nothing but persistent shells. Called once, at launch.
    pub(super) fn recover_shells_at_launch(&mut self) {
        let workspace = &mut self.persistence.terminal_workspace;
        self.recovery.layout_is_shared = workspace.fit_to_running(&persistent_shell::running());
        if self.prefs.persistent_local_shells && persistent_shell::SUPPORTED {
            self.ask_for_recovery_key();
            if self.persistence.terminal_workspace.only_persistent_locals() {
                self.restore_workspace();
            }
        }
    }

    /// On a thread of its own, because a locked keyring asks for its password
    /// before it answers.
    pub(super) fn ask_for_recovery_key(&mut self) {
        if matches!(self.recovery.key, KeyState::Asked(_) | KeyState::Known(_)) {
            return;
        }
        let (sender, answer) = std::sync::mpsc::channel();
        self.recovery.key = KeyState::Asked(answer);
        std::thread::spawn(move || {
            let mut keyring = crate::credentials::KeyringCredentialStore::new();
            let key = persistent_shell::recovery_key(&mut keyring).map(|key| {
                let unencrypted = persistent_shell::seal_leftovers(&key).unwrap_or(0);
                (key, unencrypted)
            });
            let _ = sender.send(key);
            crate::embedded_terminal::wake_output();
        });
    }

    /// Take the keyring's answer if it comes within `patience`. Returns whether
    /// there is nothing more to wait for.
    fn recovery_key_is_settled(&mut self, patience: Duration) -> bool {
        use std::sync::mpsc::RecvTimeoutError;

        let KeyState::Asked(answer) = &self.recovery.key else {
            return true;
        };
        self.recovery.key = match answer.recv_timeout(patience) {
            Ok(Ok((key, unencrypted))) => {
                match unencrypted {
                    0 => {}
                    1 => self.notices.warn(
                        "One shell was started by an older version of OpenXterm, which saves \
                         its output unencrypted. Close and reopen it to change that.",
                    ),
                    many => self.notices.warn(format!(
                        "{many} shells were started by an older version of OpenXterm, which \
                         saves their output unencrypted. Close and reopen them to change that."
                    )),
                }
                KeyState::Known(key)
            }
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => KeyState::Unavailable,
            Err(RecvTimeoutError::Timeout) => return false,
        };
        true
    }

    /// The key for a shell that is about to start, or `None` when its output
    /// cannot be saved.
    pub(super) fn recovery_key(&mut self) -> Option<&crate::recovery::RecoveryKey> {
        self.recovery_key_is_settled(KEYRING_PATIENCE);
        match &self.recovery.key {
            KeyState::Known(key) => Some(key),
            _ => None,
        }
    }

    /// Whether the saved workspace has to wait for the key: it has a shell that
    /// is gone, and what was saved of it is encrypted.
    pub(super) fn restore_has_to_wait(&mut self) -> bool {
        let workspace = &self.persistence.terminal_workspace;
        self.recovery.restore_waits = workspace.has_ended_shell(&persistent_shell::running())
            && !self.recovery_key_is_settled(KEYRING_PATIENCE);
        self.recovery.restore_waits
    }

    /// Every frame: whether the keyring has answered by now.
    pub(super) fn service_recovery_key(&mut self) {
        if self.recovery_key_is_settled(Duration::ZERO) && self.recovery.restore_waits {
            self.restore_workspace();
        }
    }

    /// Whether `snapshot` may replace the saved layout.
    pub(super) fn may_save_layout(
        &self,
        snapshot: &crate::workspace_state::WorkspaceState,
    ) -> bool {
        may_overwrite(
            snapshot.is_empty(),
            self.persistence.terminal_workspace.has_restore_offer()
                || self.recovery.layout_is_shared,
        )
    }

    /// Why persistent shells are not saved, for Settings.
    pub(super) fn why_shells_are_not_saved(&self) -> Option<&'static str> {
        if !persistent_shell::SUPPORTED {
            return Some("Not available on this system yet: local shells end with the window.");
        }
        if !self.prefs.persistent_local_shells {
            return None;
        }
        match self.recovery.key {
            KeyState::NotAsked | KeyState::Known(_) => None,
            KeyState::Asked(_) => Some(
                "Waiting for the desktop's keyring. Until it is unlocked, new shells keep \
                 running after you quit, but their output is not saved.",
            ),
            KeyState::Unavailable => Some(
                "The desktop's keyring could not be used. Shells keep running after you quit, \
                 but their output is not saved, so a restart of the computer ends them for good.",
            ),
        }
    }
}
