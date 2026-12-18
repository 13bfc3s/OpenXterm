//! Which private staging folders a crashed or killed earlier run left behind.
//!
//! The remote-edit staging folder is removed when the app drops it, which a
//! normal quit always does. A crash, a `kill -9`, or the desktop session
//! ending under the app skips that, and the folder stays in the temporary
//! directory. Each folder is named `<prefix>-<pid>-<random>`, so the next
//! start can tell its owner is gone. Only empty ones are removed (the caller
//! uses `rmdir`, which refuses anything else): a folder still holding files
//! may hold edits that never reached the server, and those are the user's.

/// The process id in a staging folder's `name`, when it is one of ours:
/// `<prefix>-<pid>-<suffix>` with a non-empty suffix.
pub fn staging_owner(name: &str, prefix: &str) -> Option<u32> {
    let rest = name.strip_prefix(prefix)?.strip_prefix('-')?;
    let (pid, suffix) = rest.split_once('-')?;
    if suffix.is_empty() || pid.is_empty() || !pid.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    pid.parse().ok()
}

/// Whether the folder `name` was left by a run that has ended: ours by name,
/// not this process's, and its process no longer running.
pub fn is_stale(name: &str, prefix: &str, own_pid: u32, running: impl Fn(u32) -> bool) -> bool {
    staging_owner(name, prefix).is_some_and(|pid| pid != own_pid && !running(pid))
}
