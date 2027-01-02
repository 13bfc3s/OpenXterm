//! OpenSSH connection multiplexing: one authenticated connection per
//! destination, reused by everything that talks to it afterwards.
//!
//! # Why this exists
//!
//! OpenXterm talks to a remote host by spawning OpenSSH, and it does that a
//! lot. A single click in the SFTP browser used to cost two whole `sftp`
//! processes — one `pwd` to find the remote home, one `ls -la` to list it —
//! and every directory the user then opened cost another. Each of those is a
//! fresh TCP connection, a fresh SSH transport handshake, a fresh key exchange
//! and a fresh authentication. On a link with any latency that is a second or
//! more *per directory*, which is why browsing felt slow next to an
//! interactive shell where `ls` is instant: the shell pays for the handshake
//! once and then reuses the channel.
//!
//! Multiplexing gives the spawn-per-operation design the same property. The
//! first connection to a destination becomes a *master* and listens on a Unix
//! socket; every later `ssh` or `sftp` for the same destination connects to
//! that socket and opens a new channel on the existing, already-authenticated
//! transport. The handshake is paid once. `ControlPersist` keeps the master
//! alive for a short while after the last client leaves, so a burst of
//! navigation shares one connection and an idle app does not hold one open
//! forever.
//!
//! Because [`ssh`](crate::ssh) and [`sftp`](crate::sftp) derive the same socket
//! path for the same destination, opening the file browser for a host you
//! already have a terminal on costs no handshake at all.
//!
//! # Security
//!
//! The control socket is an authenticated session. Anything that can connect to
//! it can open a channel on the remote host as that user, without
//! authenticating. It is therefore only ever placed inside a directory this
//! process creates with mode `0700`, and multiplexing is disabled outright
//! rather than falling back to a world-reachable location.
//!
//! # What counts as "the same connection"
//!
//! The socket path *is* the identity of the connection: anything that reaches
//! a socket gets that session, with no further authentication. Getting the
//! name wrong is therefore not a performance bug, it is a correctness and
//! security bug — a profile pinned to one key silently served by a connection
//! authenticated with another.
//!
//! The name has two halves. OpenSSH's own `%C` token (available since OpenSSH
//! 6.7) hashes local host, remote host, port and remote user; using it means
//! this module's idea of a destination cannot drift from OpenSSH's for those
//! four values. But `%C` covers *only* those four. Two saved profiles for the
//! same `deploy@files.internal:22` that differ by identity file, by jump host,
//! by authentication method or by compression hash identically — so the second
//! would ride the first's master with the wrong credentials and the wrong
//! path to the host. [`destination_discriminator`] hashes exactly what `%C`
//! leaves out and is appended to it.

use std::path::{Path, PathBuf};

use crate::sessions::{AuthMethod, SessionProfile};

/// How long a master outlives its last client, in seconds.
///
/// Long enough that browsing a directory tree, or opening a file browser for a
/// host a terminal is already on, reuses one connection. Short enough that a
/// forgotten window does not hold a session open on the server indefinitely —
/// some hosts count sessions against a limit, and an administrator watching
/// connections should not see OpenXterm linger. It only applies while the
/// application runs: on exit every master is told to stop
/// ([`crate::ssh::SshCommand::master_stop_argv`]), and an idle one closes at
/// once.
pub const CONTROL_PERSIST_SECONDS: u64 = 90;

/// Directory name created under the runtime directory for control sockets.
pub const SOCKET_DIR_NAME: &str = "openxterm";

/// The longest `ControlPath` worth attempting.
///
/// A Unix domain socket address is `sun_path[108]` on Linux, 107 usable plus
/// the NUL. OpenSSH does not bind the `ControlPath` directly: the master binds
/// a staging name and renames it into place. That name is `<path>.` plus 16
/// random characters in current OpenSSH (10.2 here), not `<path>.<pid>` as
/// this once assumed, which left the budget 9 bytes too generous: seen live,
/// a path within it failed with "too long for Unix domain socket" and the
/// session ended (exit 255), not merely unshared. 107 - 17 = 90.
///
/// Over budget, OpenSSH logs `ControlPath "…" too long for Unix domain socket`
/// and carries on without a master. That message never reaches the user here,
/// because the batch runner only surfaces stderr on a non-zero exit and an
/// unmultiplexed connection still succeeds — so the symptom would be "no
/// faster, no reason given". Refusing up front is clearer.
const MAX_CONTROL_PATH: usize = 90;

/// Bytes OpenSSH's `%C` expands to: a 40-character hex SHA-1 digest.
const EXPANDED_TOKEN_LEN: usize = 40;

/// Bytes [`destination_discriminator`] expands to, plus its `-` separator.
const DISCRIMINATOR_LEN: usize = 1 + 16;

/// Where control sockets for `runtime_dir` belong.
///
/// Pure: takes the runtime directory rather than reading the environment, so
/// the length rule below is testable without one.
pub fn socket_dir(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join(SOCKET_DIR_NAME)
}

/// The `ControlPath` value for sockets in `dir`, or `None` when `dir` is so
/// deep that the expanded socket path would risk exceeding the kernel's limit.
///
/// Returning `None` disables multiplexing for that run. That is the right
/// trade: an over-long path does not fail loudly, it produces a master that no
/// client can ever reach, so every connection pays the full handshake *and*
/// leaks a socket. Better to not ask for it.
pub fn control_path(dir: &Path, discriminator: &str) -> Option<String> {
    let dir = dir.to_str()?;
    // The '/' separator, what %C expands to, and the discriminator.
    if dir.len() + 1 + EXPANDED_TOKEN_LEN + DISCRIMINATOR_LEN > MAX_CONTROL_PATH {
        return None;
    }
    Some(format!("{dir}/%C-{discriminator}"))
}

/// A digest of everything that changes which connection is correct but that
/// OpenSSH's `%C` does not hash.
///
/// Leading version byte so that changing what belongs in here rotates every
/// socket at once instead of leaving stale ones addressable under a name whose
/// meaning has changed. Rotating costs one handshake and nothing else.
pub fn destination_discriminator(profile: &SessionProfile) -> String {
    let mut key = String::from("1");
    key.push('\x1f');
    key.push_str(match profile.auth_method {
        AuthMethod::Password => "pw",
        AuthMethod::IdentityFile => "key",
        AuthMethod::Agent => "agent",
    });
    key.push('\x1f');
    key.push_str(profile.identity_file.as_deref().unwrap_or(""));
    key.push('\x1f');
    key.push_str(
        &profile
            .jump_host
            .as_ref()
            .map(|jump| jump.proxy_jump_spec())
            .unwrap_or_default(),
    );
    key.push('\x1f');
    key.push(if profile.compression { 'C' } else { '-' });
    format!("{:016x}", fnv1a64(key.as_bytes()))
}

/// FNV-1a, hand-rolled on purpose.
///
/// Not `DefaultHasher`: SipHash is seeded per process, so a path built from it
/// would change on every launch and no master would ever be reused. This is
/// not a security boundary — `%C` and the private directory are — it only has
/// to be stable and to separate profiles that differ.
fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Arguments for a process that may reuse a master but must never become one.
///
/// This is what every `sftp` batch spawn gets, and the distinction matters
/// more than it looks. Under `ControlPersist`, the invocation that becomes the
/// master forks a background process that outlives it — and the batch runner
/// reads its child's stdout to EOF with no timeout. A persisting master that
/// held the inherited stdout write end open would turn a directory listing
/// into a permanent hang. OpenSSH reopens the detached master's stdio on
/// `/dev/null` so it does not, but the runner already documents this hazard
/// class for its own spawns, and "slow" becoming "frozen" is not a trade worth
/// leaving to another program's implementation detail.
///
/// `ControlMaster=no` still *uses* the socket. With nothing listening, ssh
/// simply connects normally, which is exactly the behaviour without any of
/// this.
pub fn control_client_args(control_path: &str) -> Vec<String> {
    vec![
        "-o".to_string(),
        "ControlMaster=no".to_string(),
        "-o".to_string(),
        format!("ControlPath={control_path}"),
    ]
}

/// The variable a terminal tab sets to its own marker, so a directory probe
/// can tell its shell from another tab's on the same connection
/// ([`crate::controllers::remote_cwd`]). An `LC_` name because stock
/// Debian, Ubuntu and SUSE servers accept `LC_*` from clients; a server
/// that does not simply never sees it.
pub const TAB_MARKER_VAR: &str = "LC_OPENXTERM_TAB";

/// Whether a line `ssh` wrote to stderr says it could not become the master
/// because another connection got there first. Such a process carries on as
/// a plain connection; started only to be the master, it has no reason to.
pub fn lost_master_race(stderr_line: &str) -> bool {
    stderr_line.contains("disabling multiplexing")
}

/// Arguments for a process that should become the master if none is listening.
///
/// Only for the long-lived interactive `ssh` a terminal tab owns, and for the
/// dedicated master in [`crate::ssh::SshCommand::master_argv`]. Both are
/// processes whose stdout nothing is waiting to reach EOF.
///
/// `SendEnv` of [`TAB_MARKER_VAR`] is here, on the master, because the
/// master forwards a multiplexed client's variables only if its *own*
/// `SendEnv` allows them. `SendEnv` adds to the user's list rather than
/// replacing it, and sends nothing when the variable is unset.
pub fn control_master_args(control_path: &str) -> Vec<String> {
    vec![
        "-o".to_string(),
        "ControlMaster=auto".to_string(),
        "-o".to_string(),
        format!("ControlPath={control_path}"),
        "-o".to_string(),
        format!("ControlPersist={CONTROL_PERSIST_SECONDS}"),
        "-o".to_string(),
        format!("SendEnv={TAB_MARKER_VAR}"),
    ]
}

/// This process's own socket directory: `<socket dir>/<pid>`.
///
/// Each OpenXterm keeps its masters apart. With one shared directory, a
/// second window quitting stopped the first one's connections, and a master
/// left by an instance that was killed (SIGKILL, a crash: nothing runs its
/// exit) was found and reused by the next one, which stayed signed in through
/// what should have been a clean break. Per-instance directories let each
/// exit stop only its own, and let the next start recognise what is left
/// over: a directory whose process is gone ([`stale_instances`]).
pub fn instance_dir(runtime_dir: &Path, pid: u32) -> PathBuf {
    socket_dir(runtime_dir).join(instance_name(pid))
}

/// An instance directory's name: the process id in base 36. Every byte of
/// the directory comes out of the socket-path budget ([`MAX_CONTROL_PATH`]);
/// a seven-digit pid takes five characters this way, not seven.
pub fn instance_name(pid: u32) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut digits = Vec::new();
    let mut rest = pid;
    loop {
        digits.push(DIGITS[(rest % 36) as usize]);
        rest /= 36;
        if rest == 0 {
            break;
        }
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

/// The process id an instance directory is named for, if `name` is one.
pub fn instance_pid(name: &str) -> Option<u32> {
    let plausible = (1..=7).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase());
    plausible
        .then(|| u32::from_str_radix(name, 36).ok())
        .flatten()
}

/// [`prepare`], in this process's [`instance_dir`].
pub fn prepare_instance(
    runtime_dir: Option<&Path>,
    pid: u32,
    discriminator: &str,
) -> Option<String> {
    let runtime_dir = runtime_dir?;
    let dir = instance_dir(runtime_dir, pid);
    let path = control_path(&dir, discriminator)?;
    create_private_dir(&socket_dir(runtime_dir)).ok()?;
    create_private_dir(&dir).ok()?;
    Some(path)
}

/// Which entries of the socket directory were left by OpenXterms that are
/// gone: directories named by a process id that is not `me` and not
/// `alive`. Anything else in it (a socket from a version that shared one
/// directory) is reported by [`legacy_sockets`] instead.
pub fn stale_instances<'a>(
    names: impl IntoIterator<Item = &'a str>,
    me: u32,
    alive: impl Fn(u32) -> bool,
) -> Vec<u32> {
    names
        .into_iter()
        .filter_map(instance_pid)
        .filter(|&pid| pid != me && !alive(pid))
        .collect()
}

/// Entries of the socket directory that are not instance directories:
/// sockets left there by versions that used one shared directory. No
/// current instance uses them, so they are always leftovers.
pub fn legacy_sockets<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    names
        .into_iter()
        .filter(|name| instance_pid(name).is_none())
        .collect()
}

/// Whether process `pid` exists. A reused id reads as alive, which only
/// leaves a leftover for a later start: never stops a live instance's.
pub fn process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        use rustix::process::{test_kill_process, Pid};
        // One that is not ours to signal is alive as well.
        i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .is_some_and(|pid| test_kill_process(pid) != Err(rustix::io::Errno::SRCH))
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true
    }
}

/// Create the socket directory with owner-only permissions and return its
/// `ControlPath`, or `None` if multiplexing cannot be set up safely.
///
/// Every failure here is a `None`, never an error: multiplexing is an
/// optimisation, and a session that cannot be made fast must still be made.
pub fn prepare(runtime_dir: Option<&Path>, discriminator: &str) -> Option<String> {
    let dir = socket_dir(runtime_dir?);
    let path = control_path(&dir, discriminator)?;
    create_private_dir(&dir).ok()?;
    Some(path)
}

/// The runtime directory to hold sockets in, from the environment.
///
/// `XDG_RUNTIME_DIR` only. It is created per-user at mode `0700` by the login
/// session and cleaned up on logout, which is exactly the lifetime and
/// exactly the permissions a credential-bearing socket wants. There is
/// deliberately no `/tmp` fallback: a shared world-writable directory is the
/// wrong place for a socket that grants access to an authenticated session,
/// and being slow is a much better outcome than being unsafe.
pub fn runtime_dir_from_env() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    if dir.is_empty() {
        return None;
    }
    Some(PathBuf::from(dir))
}

#[cfg(unix)]
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    if let Ok(existing) = std::fs::metadata(dir) {
        use std::os::unix::fs::MetadataExt;

        if !existing.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "control socket path is not a directory",
            ));
        }
        // Someone else's directory is refused, not repaired. Tightening the
        // permissions on a directory another user owns does not make it ours,
        // and they could loosen it again between the check and the connect.
        if existing.uid() != current_uid() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "control socket directory belongs to another user",
            ));
        }
        // Our own directory, left behind from an earlier run with looser
        // permissions, is tightened: it holds sockets that authenticate
        // without a password.
        if existing.permissions().mode() & 0o077 != 0 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
        return Ok(());
    }
    std::fs::DirBuilder::new().mode(0o700).create(dir)
}

#[cfg(unix)]
fn current_uid() -> u32 {
    rustix::process::getuid().as_raw()
}

#[cfg(not(unix))]
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}
