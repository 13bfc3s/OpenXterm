//! Exercise the actual daemon binary, PTY and socket without a display server.
use openxterm::{embedded_terminal::EmbeddedTerminal, persistent_shell::daemon_command};
use std::{
    fs,
    io::Write,
    os::unix::net::UnixStream,
    path::Path,
    process::{Child, Command},
    thread,
    time::Duration,
};

fn owner_of(id: u64, folder: &Path) -> Command {
    let binary = Path::new(env!("CARGO_BIN_EXE_openxterm"));
    daemon_command(binary, id, "/bin/sh", folder)
}

fn start(path: &Path) -> Child {
    let mut child = owner_of(42, path.parent().unwrap()).spawn().unwrap();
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
    fs::create_dir_all(root.join("recovery")).unwrap();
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
    let mut next = owner_of(42, file.parent().unwrap()).spawn().unwrap();
    for _ in 0..200 {
        if UnixStream::connect(&socket).is_ok() {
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

/// What a program in persistent shell `id` finds in `OPENXTERM_CONFIG_DIR`
/// when OpenXterm itself runs with `set`.
fn settings_folder_in_the_shell(id: u64, set: Option<&str>) -> String {
    let root = std::env::temp_dir().join(format!("ox-env-{id}-{}", std::process::id()));
    let folder = root.join("recovery");
    let seen = root.join("seen");
    fs::create_dir_all(&folder).unwrap();
    let mut command = owner_of(id, &folder);
    // Leads nowhere near `folder`: the argument alone has to.
    command.env("XDG_CONFIG_HOME", root.join("elsewhere"));
    match set {
        Some(value) => command.env("OPENXTERM_CONFIG_DIR", value),
        None => command.env_remove("OPENXTERM_CONFIG_DIR"),
    };
    let mut owner = command.spawn().unwrap();
    let socket = folder.join(format!("{id:016x}.sock"));
    let mut client = (0..200)
        .find_map(|_| {
            thread::sleep(Duration::from_millis(10));
            UnixStream::connect(&socket).ok()
        })
        .expect("the socket is in the folder that was named");
    let line = format!(
        "printf '%s.' \"${{OPENXTERM_CONFIG_DIR-unset}}\" > '{}'\r",
        seen.display()
    );
    client
        .write_all(&(line.len() as u32).to_be_bytes())
        .unwrap();
    client.write_all(line.as_bytes()).unwrap();
    let found = (0..200).find_map(|_| {
        thread::sleep(Duration::from_millis(10));
        let text = fs::read_to_string(&seen).ok()?;
        text.strip_suffix('.').map(str::to_string)
    });
    // The frame that ends the shell.
    client.write_all(&u32::MAX.to_be_bytes()).unwrap();
    assert!(owner.wait().unwrap().success());
    fs::remove_dir_all(root).unwrap();
    found.expect("the shell answered")
}

/// Every program run in a persistent shell was told to use the real settings
/// folder, over the folders it had been given itself.
#[test]
fn a_persistent_shell_is_not_told_the_settings_folder() {
    // The run below starts from an environment without it, which would hide one
    // that the command itself brought along.
    let command = owner_of(44, Path::new("/recovery"));
    assert_eq!(command.get_envs().collect::<Vec<_>>(), []);
    assert_eq!(settings_folder_in_the_shell(44, None), "unset");
}

/// One the user set reaches the shell as they set it, as in any other tab.
#[test]
fn a_settings_folder_the_user_chose_reaches_a_persistent_shell_unchanged() {
    assert_eq!(settings_folder_in_the_shell(45, Some("./mine")), "./mine");
}
