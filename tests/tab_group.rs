//! Every terminal in a systemd group of its own, through the real binary.
#![cfg(target_os = "linux")]

use std::ffi::OsString;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use openxterm::tab_group::{enable, grouped_argv, launch_argv, requested_command};

const BINARY: &str = env!("CARGO_BIN_EXE_openxterm");

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

/// A shell script run the way a tab's program is, with systemd unreachable
/// unless `bus` says otherwise.
fn tab(script: &str, bus: Option<&str>) -> Output {
    let mut command = Command::new(BINARY);
    command.args(["--tab-group", "/bin/sh", "-c", script]);
    if let Some(bus) = bus {
        command.env("DBUS_SESSION_BUS_ADDRESS", bus);
    }
    command.output().expect("the binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

const NO_BUS: Option<&str> = Some("unix:path=/nonexistent/openxterm-test");

/// Whether this machine has a user systemd to ask. CI machines may not.
fn has_user_systemd() -> bool {
    let has = Command::new("busctl")
        .args(["--user", "status", "org.freedesktop.systemd1"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !has {
        eprintln!("skipped: no user systemd here");
    }
    has
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ox-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn only_the_application_groups_and_only_programs_that_exist() {
    let shell = strings(&["/bin/sh", "-c", "true"]);
    assert_eq!(
        launch_argv(&shell),
        shell,
        "off until the application says so"
    );

    enable();
    assert_eq!(launch_argv(&shell), grouped_argv(&shell));
    let by_name = strings(&["sh"]);
    assert_eq!(launch_argv(&by_name), grouped_argv(&by_name));
    // These are left alone, so that the spawn itself reports what is wrong.
    for missing in ["/no/such/program", "no-such-program", "./sh", "/bin", ""] {
        let argv = strings(&[missing]);
        assert_eq!(launch_argv(&argv), argv, "{missing}");
    }
    assert!(launch_argv(&[]).is_empty());
}

#[test]
fn the_argv_it_builds_is_the_argv_it_reads() {
    let argv = strings(&["ssh", "--", "--tab-group", "a b"]);
    let built: Vec<OsString> = grouped_argv(&argv).into_iter().map(Into::into).collect();
    assert_eq!(
        requested_command(&built).unwrap(),
        os(&["ssh", "--", "--tab-group", "a b"])
    );
}

/// OpenSSH passes a password prompt as the only argument, and a server can
/// choose its text.
#[test]
fn a_password_prompt_is_never_a_command() {
    assert_eq!(requested_command(&os(&["openxterm", "--tab-group"])), None);
    assert_eq!(
        requested_command(&os(&["openxterm", "--tab-group /bin/sh"])),
        None
    );
    assert_eq!(requested_command(&os(&["openxterm"])), None);
}

#[test]
fn without_systemd_the_program_runs_all_the_same() {
    let output = tab("echo started; exit 7", NO_BUS);
    assert_eq!(text(&output.stdout), "started");
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn a_bus_that_never_answers_holds_a_tab_up_for_a_moment_only() {
    let dir = temp_dir("mute-bus");
    let socket = dir.join("bus");
    let _listener = UnixListener::bind(&socket).unwrap();
    let begun = Instant::now();
    let output = tab(
        "echo started",
        Some(&format!("unix:path={}", socket.display())),
    );
    assert_eq!(text(&output.stdout), "started");
    assert!(begun.elapsed() < Duration::from_secs(5));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_password_session_s_program_runs_instead_of_the_prompt() {
    let output = Command::new(BINARY)
        .args([
            "--tab-group",
            "/bin/sh",
            "-c",
            "echo $OPENXTERM_ASKPASS_REF",
        ])
        .env("OPENXTERM_ASKPASS_REF", "reference")
        .env("DBUS_SESSION_BUS_ADDRESS", NO_BUS.unwrap())
        .output()
        .unwrap();
    assert_eq!(text(&output.stdout), "reference");
}

#[test]
fn a_program_that_cannot_start_says_so() {
    let output = Command::new(BINARY)
        .args(["--tab-group", "/no/such/program"])
        .env("DBUS_SESSION_BUS_ADDRESS", NO_BUS.unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(127));
    assert!(text(&output.stderr).starts_with("openxterm: /no/such/program: "));
}

#[test]
fn each_program_has_a_group_and_keeps_its_pid() {
    if !has_user_systemd() {
        return;
    }
    // `$$` is the shell's pid; what it starts must be in the group too.
    let script = "echo $$; cat /proc/$$/cgroup; cat /proc/self/cgroup";
    let start = || {
        let child = Command::new(BINARY)
            .args(["--tab-group", "/bin/sh", "-c", script])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let pid = child.id();
        (pid, text(&child.wait_with_output().unwrap().stdout))
    };
    let mut groups = Vec::new();
    for _ in 0..2 {
        let (pid, output) = start();
        let lines: Vec<&str> = output.lines().collect();
        assert_eq!(lines[0], pid.to_string());
        assert!(lines[1].contains("/openxterm-tab-"), "{output}");
        assert_eq!(lines[1], lines[2]);
        groups.push(lines[1].to_string());
    }
    assert_ne!(groups[0], groups[1]);
}

/// The setting that lets a tab outlive a program killed for its memory.
#[test]
fn the_rest_of_a_tab_goes_on_when_a_program_in_it_is_killed() {
    if !has_user_systemd() {
        return;
    }
    let output = tab(
        "systemctl --user show --value -p OOMPolicy \
         \"$(basename \"$(cut -d: -f3 /proc/self/cgroup)\")\"",
        None,
    );
    assert_eq!(text(&output.stdout), "continue");
}

#[test]
fn a_persistent_shell_has_a_group_too() {
    if !has_user_systemd() {
        return;
    }
    let root = temp_dir("daemon-group");
    let mut daemon =
        openxterm::persistent_shell::daemon_command(Path::new(BINARY), 43, "/bin/sh", &root)
            .spawn()
            .unwrap();
    let cgroup = Path::new("/proc")
        .join(daemon.id().to_string())
        .join("cgroup");
    let begun = Instant::now();
    let mut found = false;
    while !found && begun.elapsed() < Duration::from_secs(3) {
        found = std::fs::read_to_string(&cgroup)
            .unwrap_or_default()
            .contains("/openxterm-tab-");
        std::thread::sleep(Duration::from_millis(10));
    }
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(found);
}
