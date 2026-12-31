//! A systemd group (a scope) of its own for every terminal.
//!
//! The desktop starts OpenXterm in one scope, and everything it starts is
//! born there. When Linux runs out of memory and kills a process, systemd
//! stops the whole scope that process was in: one runaway program in one
//! tab closed the window and every other tab.
//!
//! So a tab's program is started through this binary (`--tab-group`), which
//! asks the user's systemd for a new scope around itself and then becomes the
//! program: same process, same pid, same terminal. Moving first is what puts
//! everything the program starts in the scope too. `OOMPolicy=continue` keeps
//! the tab's shell alive when only a program in it was killed.
//!
//! None of this may stop a tab from opening. Without systemd, or when it does
//! not answer in time, the program starts where it would have without it.

use std::ffi::OsString;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use zbus::zvariant::Value;

const FLAG: &str = "--tab-group";

/// This binary, even after an update replaced the file it was started from.
const THIS_BINARY: &str = "/proc/self/exe";

/// How long a tab may wait for systemd. It answers in a few milliseconds.
const PATIENCE: Duration = Duration::from_secs(1);

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Give the terminals opened from now on a group each. Only the application's
/// own binary understands the argv this leads to, so `main` turns it on.
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

/// The argv that starts `argv` in a group of its own. It is `argv` itself
/// when groups are off, and when the program cannot be found: the caller's
/// spawn then fails as it always did, instead of opening a tab that ends.
pub fn launch_argv(argv: &[String]) -> Vec<String> {
    if ENABLED.load(Ordering::Relaxed) && argv.first().is_some_and(|program| is_found(program)) {
        grouped_argv(argv)
    } else {
        argv.to_vec()
    }
}

/// `argv` started through this binary's `--tab-group` mode.
pub fn grouped_argv(argv: &[String]) -> Vec<String> {
    [THIS_BINARY, FLAG]
        .into_iter()
        .map(String::from)
        .chain(argv.iter().cloned())
        .collect()
}

fn is_found(program: &str) -> bool {
    let executable = |path: &Path| {
        path.is_file() && rustix::fs::access(path, rustix::fs::Access::EXEC_OK).is_ok()
    };
    if program.contains('/') {
        // A relative path is relative to the tab's folder, not to ours.
        return program.starts_with('/') && executable(Path::new(program));
    }
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| executable(&dir.join(program))))
}

/// The command to run when `args` (argv, with this binary first) asks for the
/// `--tab-group` mode. The flag alone does not: OpenSSH calls this binary with
/// a password prompt as its only argument, and a server can choose that text.
pub fn requested_command(args: &[OsString]) -> Option<&[OsString]> {
    match args {
        [_, flag, command @ ..] if flag == FLAG && !command.is_empty() => Some(command),
        _ => None,
    }
}

/// Move this process into a group of its own, then become `command`. Returns
/// only when the command could not be started.
pub fn run(command: &[OsString]) -> io::Error {
    join_own_group();
    match command.split_first() {
        Some((program, args)) => Command::new(program).args(args).exec(),
        None => io::Error::new(io::ErrorKind::InvalidInput, "empty command"),
    }
}

/// Move this process into a new group of its own and wait until it is there.
/// `false` when it stays where it was.
pub fn join_own_group() -> bool {
    // The time keeps the name free: what a tab left running holds on to its
    // group, and pids come round again.
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scope = format!("openxterm-tab-{}-{started}.scope", std::process::id());
    let deadline = Instant::now() + PATIENCE;

    let (answer, answered) = mpsc::channel();
    let name = scope.clone();
    let asking = thread::Builder::new().spawn(move || {
        let _ = answer.send(start_scope(&name).is_ok());
    });
    if asking.is_err() || answered.recv_timeout(PATIENCE) != Ok(true) {
        return false;
    }
    // systemd has accepted the job; the move itself follows.
    loop {
        if std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|own| own.contains(&scope)) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn start_scope(name: &str) -> zbus::Result<()> {
    let bus = zbus::blocking::Connection::session()?;
    let start = |keep_the_rest: bool| {
        let mut properties: Vec<(&str, Value)> = vec![
            ("Description", "OpenXterm terminal".into()),
            // 0 is "whoever is asking". Our own idea of our pid is wrong for
            // systemd when we run in a container that shares its bus.
            ("PIDs", vec![0u32].into()),
            // Forget the group once it is empty, however it ended.
            ("CollectMode", "inactive-or-failed".into()),
        ];
        if keep_the_rest {
            properties.push(("OOMPolicy", "continue".into()));
        }
        let auxiliary: Vec<(&str, Vec<(&str, Value)>)> = Vec::new();
        bus.call_method(
            Some("org.freedesktop.systemd1"),
            "/org/freedesktop/systemd1",
            Some("org.freedesktop.systemd1.Manager"),
            "StartTransientUnit",
            &(name, "fail", properties, auxiliary),
        )
        .map(drop)
    };
    // systemd before 253 has no OOMPolicy for scopes. A group without it
    // still protects the other tabs.
    start(true).or_else(|_| start(false))
}
