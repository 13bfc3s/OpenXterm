//! Exercise the actual daemon binary, PTY and socket without a display server.
use openxterm::embedded_terminal::EmbeddedTerminal;
use std::{
    fs,
    path::Path,
    process::{Child, Command},
    thread,
    time::Duration,
};

fn start(path: &Path) -> Child {
    let mut child = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .args(["--daemon", "42", "/bin/sh"])
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if path.exists() {
            return child;
        }
        assert!(child.try_wait().unwrap().is_none());
        thread::sleep(Duration::from_millis(10));
    }
    panic!("socket never appeared");
}
fn wait(t: &mut EmbeddedTerminal, s: &str) {
    for _ in 0..200 {
        if t.lines().join("\n").contains(s) {
            return;
        }
        thread::sleep(Duration::from_millis(15));
    }
    panic!("missing {s}: {:?}", t.lines());
}
#[test]
fn native_reattach_then_recover_after_daemon_loss() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("ox-native-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    std::env::set_var("OPENXTERM_CONFIG_DIR", &root);
    let file = root.join("recovery/000000000000002a");
    let socket = file.with_extension("sock");
    let mut daemon = start(&socket);
    let connect = || EmbeddedTerminal::persistent("test", "/bin/sh", None, Some(42)).unwrap();
    let mut term = connect();
    term.resize(96, 32);
    term.write_input(b"cd /tmp && x=alive && echo saved-$x && stty size\r");
    wait(&mut term, "saved-alive");
    wait(&mut term, "32 96");
    term.write_input(b"echo unseen-$x");
    drop(term);
    thread::sleep(Duration::from_millis(150));
    let mut term = connect();
    wait(&mut term, "saved-alive");
    assert!(!term.lines().join("\n").contains("unseen-alive"));
    term.write_input(b"\recho live-$x\r");
    wait(&mut term, "unseen-alive");
    wait(&mut term, "live-alive");
    // Output arriving after disconnect must still reach the next checkpoint.
    term.write_input(b"sleep 0.5; echo detached-$x\r");
    drop(term);
    for _ in 0..150 {
        if fs::read_to_string(&file)
            .unwrap_or_default()
            .contains("detached-alive")
        {
            break;
        }
        thread::sleep(Duration::from_millis(40));
    }
    assert!(fs::read_to_string(&file)
        .unwrap()
        .contains("detached-alive"));
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    // A hard stop leaves the socket on disk. Wait for the replacement to bind.
    let mut next = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .args(["--daemon", "42", "/bin/sh"])
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let mut term = connect();
    wait(&mut term, "New shell started");
    wait(&mut term, "detached-alive");
    wait(&mut term, "live-alive");
    // Output arriving after disconnect must still reach the next checkpoint.
    term.write_input(b"sleep 0.5; echo detached-$x\r");
    term.write_input(b"echo recovered-$PWD-${x:-empty}\r");
    wait(&mut term, "recovered-/tmp-empty");
    term.end_persistent_session();
    for _ in 0..150 {
        if next.try_wait().unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(next.try_wait().unwrap().unwrap().success());
    assert!(!file.exists());
    assert!(!socket.exists());
    fs::remove_dir_all(root).unwrap();
}
