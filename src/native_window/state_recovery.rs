//! The key persistent shells are saved with, as it comes from the keyring, and
//! a restore that waits for it.

use crate::recovery::RecoveryKey;

/// The key, and how many shells an older version still saves unencrypted.
pub(super) type KeyAnswer = Result<(RecoveryKey, usize), crate::diagnostics::AppError>;

#[derive(Default)]
pub(super) enum KeyState {
    /// Persistent shells are off.
    #[default]
    NotAsked,
    /// The keyring is asking for its password, or is only slow.
    Asked(std::sync::mpsc::Receiver<KeyAnswer>),
    Known(RecoveryKey),
    /// There is no keyring, or it stayed locked.
    Unavailable,
}

#[derive(Default)]
pub(super) struct Recovery {
    pub(super) key: KeyState,
    /// The saved workspace is to be restored once the keyring has answered.
    pub(super) restore_waits: bool,
    /// The saved layout has shells another window shows, so it is that
    /// window's layout.
    pub(super) layout_is_shared: bool,
}
