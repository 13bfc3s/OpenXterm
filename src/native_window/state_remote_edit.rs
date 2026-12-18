//! Edit-locally support: the private staging folder downloads are opened from,
//! and the watch that uploads them again when saved.

use super::*;

pub(super) struct RemoteEditState {
    /// Process-private, unpredictable root for remote-edit copies. Dropping
    /// it removes all staged files on normal application shutdown.
    pub(super) staging: Option<crate::secure_storage::PrivateTempDir>,
    /// Which files open for editing hold a save not uploaded yet, by local
    /// copy, and when that was last checked.
    pub(super) saves: crate::controllers::remote_edit::SaveWatch<std::path::PathBuf>,
    pub(super) saves_checked: Option<std::time::Instant>,
}

impl Default for RemoteEditState {
    fn default() -> Self {
        Self {
            staging: {
                // Named with this process's id, so a later start can tell a
                // folder left by a crash from a running window's.
                let base = std::env::temp_dir();
                crate::secure_storage::sweep_stale_private_dirs(&base, REMOTE_EDIT_STAGING_PREFIX);
                crate::secure_storage::PrivateTempDir::create_in(
                    &base,
                    &format!("{REMOTE_EDIT_STAGING_PREFIX}-{}", std::process::id()),
                )
                .ok()
            },
            saves: Default::default(),
            saves_checked: None,
        }
    }
}
