//! Stopping and sweeping SSH control masters.

use super::*;

/// A standalone tunnel's `ssh`, and the last line it wrote to stderr.
///
/// stderr is drained by a thread for the life of the process. A tunnel can
/// run for days, and `ssh` writes a line for every forwarded connection that
/// fails to open; a pipe nobody reads fills up and then blocks the tunnel.
/// Run `argv` with no stdin and return its stdout if it exits successfully
/// within `limit`; otherwise kill it and return `None`.
/// A command to run: its argv and the environment it adds.
pub type CommandLine = (Vec<String>, Vec<(String, String)>);

/// Run every `ssh -O stop` at once and wait for them, but never hold up
/// the exit for more than two seconds: each only talks to a local socket.
pub(super) fn stop_control_masters(commands: Vec<CommandLine>) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let mut children: Vec<std::process::Child> = commands
        .into_iter()
        .filter_map(|(argv, envs)| {
            std::process::Command::new(argv.first()?)
                .args(&argv[1..])
                .envs(envs)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .ok()
        })
        .collect();
    while !children.is_empty() && std::time::Instant::now() < deadline {
        children.retain_mut(|child| matches!(child.try_wait(), Ok(None)));
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    for mut child in children {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// OpenSSH on Windows has no shared connections, so no sockets either.
fn is_socket(kind: std::fs::FileType) -> bool {
    #[cfg(unix)]
    return std::os::unix::fs::FileTypeExt::is_socket(&kind);
    #[cfg(not(unix))]
    {
        let _ = kind;
        false
    }
}

/// The sockets in `dir`, as `ssh -O exit` commands that end their masters.
pub(super) fn socket_exit_commands(dir: &std::path::Path) -> Vec<CommandLine> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(is_socket))
        .map(|entry| {
            let socket = entry.path().to_string_lossy().into_owned();
            (SshCommand::exit_socket_argv(&socket), Vec::new())
        })
        .collect()
}

/// End the shared connections left by OpenXterms that are gone (a crash, a
/// SIGKILL: nothing ran their exit) and remove their socket directories, so
/// none is found and reused. Run at startup, off the UI thread.
pub fn sweep_stale_masters(runtime_dir: &std::path::Path) {
    let socket_dir = crate::control_master::socket_dir(runtime_dir);
    let names: Vec<String> = std::fs::read_dir(&socket_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    let stale = crate::control_master::stale_instances(
        names.iter().map(String::as_str),
        std::process::id(),
        crate::control_master::process_alive,
    );
    let mut commands = socket_exit_commands(&socket_dir);
    for pid in &stale {
        commands.extend(socket_exit_commands(
            &socket_dir.join(crate::control_master::instance_name(*pid)),
        ));
    }
    if commands.is_empty() && stale.is_empty() {
        return;
    }
    crate::logging::record(
        crate::logging::Level::Info,
        None,
        "ending shared connections left by an earlier OpenXterm",
        &[("count", &commands.len().to_string())],
    );
    stop_control_masters(commands);
    for pid in stale {
        let _ = std::fs::remove_dir_all(socket_dir.join(crate::control_master::instance_name(pid)));
    }
    for name in crate::control_master::legacy_sockets(names.iter().map(String::as_str)) {
        let _ = std::fs::remove_file(socket_dir.join(name));
    }
}

pub(super) fn run_with_timeout(
    argv: &[String],
    envs: &[(String, String)],
    limit: std::time::Duration,
) -> Option<String> {
    use std::io::Read;
    let (program, args) = argv.split_first()?;
    let mut child = std::process::Command::new(program)
        .args(args)
        .envs(envs.iter().map(|(key, value)| (key, value)))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let deadline = std::time::Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let text = reader.join().ok()?;
    status.filter(|status| status.success()).map(|_| text)
}
