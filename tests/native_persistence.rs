//! Exercise the actual daemon binary, PTY and socket without a display server.
#![cfg(unix)]

use openxterm::{
    controllers::terminal_workspace::RunningShell,
    embedded_terminal::EmbeddedTerminal,
    persistent_shell::{self, daemon_command, spawn_owner},
    recovery::{is_sealed, RecoveryKey},
};
use std::{
    fs,
    io::Write,
    os::unix::net::UnixStream,
    path::Path,
    process::{Child, Command},
    sync::OnceLock,
    thread,
    time::Duration,
};

fn owner_of(id: u64, folder: &Path) -> Command {
    let binary = Path::new(env!("CARGO_BIN_EXE_openxterm"));
    daemon_command(binary, id, "/bin/sh", folder)
}

/// The folder every test here has its shells in, as [`EmbeddedTerminal`] finds
/// it: the environment is one for all of them.
fn recovery_folder() -> &'static Path {
    static FOLDER: OnceLock<std::path::PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("ox-native-{}", std::process::id()));
        fs::create_dir_all(root.join("recovery")).unwrap();
        std::env::set_var("OPENXTERM_CONFIG_DIR", &root);
        root.join("recovery")
    })
}

fn connect(id: u64) -> std::io::Result<EmbeddedTerminal> {
    EmbeddedTerminal::persistent("test", "/bin/sh", None, Some(id), None)
}

/// Start the owner of shell `id` and wait until it can be connected to. One
/// that was stopped hard leaves its socket on disk, so that is no sign.
fn start(id: u64, key: Option<&RecoveryKey>) -> Child {
    let path = recovery_folder().join(format!("{id:016x}.sock"));
    let lock = path.with_extension("lock");
    let mut child = spawn_owner(owner_of(id, recovery_folder()), key).unwrap();
    for _ in 0..200 {
        if persistent_shell::is_running(id) && lock.exists() && path.exists() {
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
    let key = RecoveryKey::generate().unwrap();
    let file = recovery_folder().join("000000000000002a");
    let socket = file.with_extension("sock");
    let mut daemon = start(42, Some(&key));
    let connect = || connect(42).unwrap();
    let saved = || {
        let contents = key.open(42, &fs::read(&file).ok()?)?;
        String::from_utf8(contents).ok()
    };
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
        if saved().unwrap_or_default().contains("detached-alive") {
            break;
        }
        thread::sleep(Duration::from_millis(40));
    }
    assert!(saved().unwrap().contains("detached-alive"));
    let on_disk = String::from_utf8_lossy(&fs::read(&file).unwrap()).into_owned();
    for plain in ["alive", "cwd", "/tmp", "echo"] {
        assert!(!on_disk.contains(plain), "{plain} is readable on disk");
    }
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    // A hard stop leaves the socket on disk. Wait for the replacement to bind.
    let mut next = spawn_owner(owner_of(42, recovery_folder()), Some(&key)).unwrap();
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
    // On macOS `/tmp` is a link, and the folder is saved as what it leads to.
    let folder = fs::canonicalize("/tmp").unwrap();
    wait(&mut term, &format!("recovered-{}-empty", folder.display()));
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
}

fn wait_for_end(owner: &mut Child) {
    for _ in 0..300 {
        if owner.try_wait().unwrap().is_some() {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("the shell did not end");
}

/// No keyring: a shell still outlives the window, and nothing of it is written,
/// not even unencrypted.
#[test]
fn without_a_key_a_shell_lives_on_and_nothing_is_saved() {
    let file = recovery_folder().join("0000000000000050");
    let mut owner = start(0x50, None);
    let mut term = connect(0x50).unwrap();
    term.write_input(b"x=alive; echo first-$x\r");
    wait(&mut term, "first-alive");
    // Saving is due at once when the window goes, and every five seconds.
    drop(term);
    thread::sleep(Duration::from_millis(5500));
    let mut term = connect(0x50).unwrap();
    wait(&mut term, "first-alive");
    term.write_input(b"echo second-$x\r");
    wait(&mut term, "second-alive");
    assert!(!file.exists());
    term.end_persistent_session();
    wait_for_end(&mut owner);
}

/// What was saved with a key that is out of reach stays as it is, for when the
/// keyring is back.
#[test]
fn a_saved_shell_that_cannot_be_read_is_left_alone() {
    let key = RecoveryKey::generate().unwrap();
    let file = recovery_folder().join("0000000000000051");
    let sealed = key.seal(0x51, br#"{"cwd":"/tmp","text":"kept"}"#).unwrap();
    fs::write(&file, &sealed).unwrap();
    let mut owner = start(0x51, None);
    let mut term = connect(0x51).unwrap();
    term.write_input(b"echo new-$PWD\r");
    wait(&mut term, "new-/");
    assert!(!term.lines().join("\n").contains("kept"));
    drop(term);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(fs::read(&file).unwrap(), sealed);
    owner.kill().unwrap();
    owner.wait().unwrap();
}

/// A shell left with `exit` is over: what it printed is not kept. One that was
/// ended from outside, as at a shutdown, is there to be recovered.
#[test]
fn only_a_shell_that_was_ended_from_outside_stays_on_disk() {
    for (id, end, kept) in [
        (0x52, &b"exit\r"[..], false),
        (0x53, b"exit 1\r", false),
        (0x54, b"kill -HUP $$\r", true),
        (0x55, b"exit 143\r", true),
    ] {
        let key = RecoveryKey::generate().unwrap();
        let file = recovery_folder().join(format!("{id:016x}"));
        let mut owner = start(id, Some(&key));
        drop(connect(id).unwrap());
        for _ in 0..150 {
            if file.exists() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(is_sealed(&fs::read(&file).unwrap()));
        connect(id).unwrap().write_input(end);
        wait_for_end(&mut owner);
        assert_eq!(file.exists(), kept, "{}", String::from_utf8_lossy(end));
    }
}

/// A second window used to take the shells of the first one away.
#[test]
fn a_shell_is_shown_by_one_window_at_a_time() {
    let mut owner = start(0x56, None);
    let state = || {
        persistent_shell::running()
            .into_iter()
            .find(|shell| shell.id == 0x56)
    };
    let shown = |in_use| Some(RunningShell { id: 0x56, in_use });
    assert_eq!(state(), shown(false));
    let mut first = connect(0x56).unwrap();
    assert_eq!(state(), shown(true));
    let refused = connect(0x56).err().expect("it is taken").to_string();
    assert!(refused.contains("another OpenXterm window"), "{refused}");
    first.write_input(b"echo still-$((40 + 2))\r");
    wait(&mut first, "still-42");
    drop(first);
    let mut again = connect(0x56).unwrap();
    wait(&mut again, "still-42");
    again.end_persistent_session();
    wait_for_end(&mut owner);
    assert_eq!(state(), None);
    assert!(!persistent_shell::is_running(0x56));
}

/// On macOS the first of these ended the shell.
#[test]
fn a_window_that_is_gone_at_once_does_not_end_the_shell() {
    let mut owner = start(0x59, None);
    for _ in 0..20 {
        drop(UnixStream::connect(recovery_folder().join("0000000000000059.sock")).unwrap());
    }
    let mut term = connect(0x59).unwrap();
    term.write_input(b"x=here; echo still-$x\r");
    wait(&mut term, "still-here");
    term.end_persistent_session();
    wait_for_end(&mut owner);
}

/// Up to 0.7.3 the output was saved unencrypted.
#[test]
fn what_an_older_version_saved_is_encrypted_and_can_still_be_recovered() {
    let key = RecoveryKey::generate().unwrap();
    let plain = br#"{"cwd":"/tmp","text":"from before"}"#;
    let ended = recovery_folder().join("0000000000000057");
    let running = recovery_folder().join("0000000000000058");
    fs::write(&ended, plain).unwrap();
    // Without a key it writes nothing itself, as if it were the older version.
    let mut owner = start(0x58, None);
    fs::write(&running, plain).unwrap();

    assert_eq!(persistent_shell::seal_leftovers(&key).unwrap(), 1);
    assert_eq!(fs::read(&running).unwrap(), plain);
    let sealed = fs::read(&ended).unwrap();
    assert!(is_sealed(&sealed));
    assert_eq!(key.open(0x57, &sealed).unwrap(), plain);
    connect(0x58).unwrap().end_persistent_session();
    wait_for_end(&mut owner);

    let mut owner = start(0x57, Some(&key));
    let mut term = connect(0x57).unwrap();
    wait(&mut term, "from before");
    term.write_input(b"echo in-$PWD\r");
    let folder = fs::canonicalize("/tmp").unwrap();
    wait(&mut term, &format!("in-{}", folder.display()));
    term.end_persistent_session();
    wait_for_end(&mut owner);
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
