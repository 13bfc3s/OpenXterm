//! OpenXterm's SSH, SFTP and tunnel code against a real OpenSSH server.
//!
//! Everything else tests argv and parsers against fakes; these run the same
//! adapters against a server you name, so a change in how OpenSSH or a
//! server behaves shows up here rather than in someone's session. They are
//! `#[ignore]`d and need a server: `tools/live-ssh-local.sh` starts a
//! disposable one in a container and runs them (as CI does), or name your own:
//!
//! ```text
//! OPENXTERM_LIVE_HOST=myserver cargo test --test live_ssh -- --ignored --test-threads=1
//! ```
//!
//! `OPENXTERM_LIVE_HOST` is passed to `ssh` as the host, so a `Host` alias
//! from `~/.ssh/config` works, with its user, key and options. Authentication
//! must not prompt: use a key the agent holds or one without a passphrase.
//! `OPENXTERM_LIVE_PORT` and `OPENXTERM_LIVE_USER` override the port (default
//! 22) and user.
//!
//! **What it touches on the server:** one new directory in the login's home,
//! `openxterm-live-<pid>-<time>`, which every test that creates it removes
//! again, even when the test fails. Nothing outside it is written. The
//! tunnel test forwards a free local port to the server's own SSH port, on
//! 127.0.0.1 only.
//!
//! See `docs/development/live-ssh-tests.md`.
#![cfg(target_os = "linux")]

use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use openxterm::embedded_terminal::EmbeddedTerminal;
use openxterm::file_browser::SftpListingProvider;
use openxterm::sessions::SessionProfile;
use openxterm::sftp::{
    copy_tree_plan, walk_remote_tree, ConflictPolicy, FileOperationPlan,
    OpenSshSftpListingProvider, RemoteEntryKind, RemotePath, SftpConnectionPlan,
};
use openxterm::ssh::SshCommand;
use openxterm::tunnels::{port_is_listening, PortForward};

const SKIPPED: &str = "set OPENXTERM_LIVE_HOST to an SSH host to run the live tests \
                       (see the top of tests/live_ssh.rs)";

/// The profile the app would save for the live host.
fn live_profile() -> SessionProfile {
    let host = std::env::var("OPENXTERM_LIVE_HOST")
        .ok()
        .filter(|host| !host.trim().is_empty())
        .expect(SKIPPED);
    SessionProfile {
        name: "live".to_string(),
        host,
        port: std::env::var("OPENXTERM_LIVE_PORT")
            .ok()
            .and_then(|port| port.parse().ok())
            .unwrap_or(22),
        username: std::env::var("OPENXTERM_LIVE_USER").unwrap_or_default(),
        ..SessionProfile::default()
    }
}

fn sftp(profile: &SessionProfile) -> OpenSshSftpListingProvider {
    OpenSshSftpListingProvider::new(SftpConnectionPlan::from_profile(profile).expect("sftp plan"))
}

fn remote(path: &str) -> RemotePath {
    RemotePath::new(path).expect("remote path")
}

/// A directory of this run's own in the login's home, removed on drop by a
/// separate `ssh rm -rf` that does not depend on the code under test.
struct RemoteScratch {
    profile: SessionProfile,
    path: RemotePath,
}

impl RemoteScratch {
    fn create(profile: &SessionProfile) -> Self {
        let home = sftp(profile).resolve_home_dir().expect("remote home");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let name = format!("openxterm-live-{}-{stamp}", std::process::id());
        let path = remote(&format!("{}/{name}", home.as_str().trim_end_matches('/')));
        sftp(profile)
            .execute_operation(&FileOperationPlan::mkdir(path.clone()))
            .expect("create the remote scratch directory");
        Self {
            profile: profile.clone(),
            path,
        }
    }

    fn child(&self, name: &str) -> RemotePath {
        remote(&format!("{}/{name}", self.path.as_str()))
    }
}

impl Drop for RemoteScratch {
    fn drop(&mut self) {
        let name = self.path.file_name();
        // The name was made above; refuse anything else rather than trust it.
        assert!(name.starts_with("openxterm-live-") && !name.contains('/'));
        let mut argv = SshCommand::from_profile(&self.profile)
            .expect("ssh argv")
            .argv()
            .to_vec();
        argv.extend(["rm".into(), "-rf".into(), "--".into(), name.to_string()]);
        let _ = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .output();
    }
}

/// A local directory of this run's own, removed on drop.
struct LocalScratch(PathBuf);

impl LocalScratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "openxterm-live-{}-{tag}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("local scratch");
        Self(dir)
    }
}

impl Drop for LocalScratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wait_until(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

fn screen_has(terminal: &EmbeddedTerminal, needle: &str) -> bool {
    terminal.lines().iter().any(|line| line.contains(needle))
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_session_terminal_runs_commands_and_ends_when_the_shell_exits() {
    let profile = live_profile();
    let argv = SshCommand::from_profile(&profile)
        .expect("ssh argv")
        .argv()
        .to_vec();
    let mut terminal = EmbeddedTerminal::spawn("live", &argv, 100, 30).expect("pty spawn");

    // Typed before the prompt is drawn, the line waits in the pty for the
    // shell; the sum shows the shell ran it rather than echoing it.
    terminal.write_input(b"echo openxterm-live-$((40 + 2))\n");
    assert!(
        wait_until(Duration::from_secs(20), || screen_has(
            &terminal,
            "openxterm-live-42"
        )),
        "no command output: {:#?}",
        terminal.lines()
    );

    // A full-screen program takes the alternate screen and gives it back.
    terminal.write_input(b"printf '\\033[?1049h'; sleep 1; printf '\\033[?1049l'\n");
    assert!(wait_until(Duration::from_secs(5), || terminal
        .alternate_screen_active()));
    assert!(wait_until(Duration::from_secs(10), || !terminal
        .alternate_screen_active()));

    // The pty size reaches the remote side.
    terminal.resize(120, 40);
    terminal.write_input(b"stty size\n");
    assert!(
        wait_until(Duration::from_secs(10), || screen_has(&terminal, "40 120")),
        "remote did not see the resize: {:#?}",
        terminal.lines()
    );

    terminal.write_input(b"exit\n");
    assert!(
        wait_until(Duration::from_secs(15), || !terminal.is_running()),
        "session did not end after exit"
    );
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn sftp_lists_and_round_trips_files_with_awkward_names() {
    let profile = live_profile();
    let scratch = RemoteScratch::create(&profile);
    let local = LocalScratch::new("files");
    let provider = sftp(&profile);

    let name = "a file with spaces, ünïcödé & 'quotes'.txt";
    let body: Vec<u8> = (0..200_000u32).map(|n| (n * 7 % 251) as u8).collect();
    let source = local.0.join(name);
    std::fs::write(&source, &body).expect("local file");

    provider
        .execute_operation(&FileOperationPlan::upload(
            source.to_string_lossy(),
            scratch.child(name),
            ConflictPolicy::Overwrite,
        ))
        .expect("upload");
    let listing = provider.list_dir(&scratch.path).expect("listing");
    let entry = listing
        .iter()
        .find(|entry| entry.path.file_name() == name)
        .unwrap_or_else(|| panic!("uploaded file not listed: {listing:#?}"));
    assert_eq!(entry.kind, RemoteEntryKind::File);
    assert_eq!(entry.size(), body.len() as u64);
    assert!(entry.modified().is_some());

    let renamed = "renamed [1].bin";
    provider
        .execute_operation(&FileOperationPlan::rename(
            scratch.child(name),
            scratch.child(renamed),
            ConflictPolicy::FailIfExists,
        ))
        .expect("rename");

    let back = local.0.join("downloaded.bin");
    provider
        .execute_operation(&FileOperationPlan::download(
            scratch.child(renamed),
            back.to_string_lossy(),
            ConflictPolicy::Overwrite,
        ))
        .expect("download");
    assert_eq!(std::fs::read(&back).expect("downloaded file"), body);

    provider
        .execute_operation(&FileOperationPlan::delete(scratch.child(renamed)))
        .expect("delete");
    assert!(provider
        .list_dir(&scratch.path)
        .expect("listing")
        .iter()
        .all(|entry| entry.path.file_name() != renamed));
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn sftp_moves_folders_both_ways_and_deletes_a_tree_without_following_links() {
    let profile = live_profile();
    let scratch = RemoteScratch::create(&profile);
    let local = LocalScratch::new("tree");
    let provider = sftp(&profile);

    let tree = local.0.join("project");
    std::fs::create_dir_all(tree.join("src/deep")).expect("local tree");
    std::fs::write(tree.join("README"), b"top").expect("file");
    std::fs::write(tree.join("src/main.rs"), b"fn main() {}").expect("file");
    std::fs::write(tree.join("src/deep/data.txt"), b"deep").expect("file");
    provider
        .execute_operation(
            &FileOperationPlan::upload(
                tree.to_string_lossy(),
                scratch.child("project"),
                ConflictPolicy::Overwrite,
            )
            .with_recursive(),
        )
        .expect("recursive upload");

    // A link inside the tree to a directory outside it: deleting the tree
    // must remove the link and leave its target alone.
    let outside = scratch.child("outside");
    provider
        .execute_operation(&FileOperationPlan::mkdir(outside.clone()))
        .expect("mkdir");
    let mut argv = SshCommand::from_profile(&profile)
        .expect("ssh argv")
        .argv()
        .to_vec();
    argv.extend([
        "ln".to_string(),
        "-s".to_string(),
        "--".to_string(),
        outside.as_str().to_string(),
        scratch.child("project/link-out").as_str().to_string(),
    ]);
    assert!(Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .status()
        .expect("ssh ln")
        .success());

    let back = local.0.join("back");
    provider
        .execute_operation(
            &FileOperationPlan::download(
                scratch.child("project"),
                back.to_string_lossy(),
                ConflictPolicy::Overwrite,
            )
            .with_recursive(),
        )
        .expect("recursive download");
    assert_eq!(
        std::fs::read(back.join("src/deep/data.txt")).expect("deep file came back"),
        b"deep"
    );

    let walked = walk_remote_tree(
        &scratch.child("project"),
        |directory| provider.list_dir(directory),
        &|| false,
    )
    .expect("walk")
    .expect("not cancelled");
    assert!(walked
        .files
        .iter()
        .any(|path| path.file_name() == "link-out"));
    provider
        .execute_operation(&FileOperationPlan::DeleteTree {
            root: scratch.child("project"),
            files: walked.files,
            directories: walked.directories,
        })
        .expect("delete tree");
    let left: Vec<String> = provider
        .list_dir(&scratch.path)
        .expect("listing")
        .into_iter()
        .map(|entry| entry.path.file_name().to_string())
        .filter(|name| name != "." && name != "..")
        .collect();
    assert_eq!(left, vec!["outside".to_string()]);
}

/// The names in a remote folder, sorted, without `.` and `..`.
fn names_in(provider: &OpenSshSftpListingProvider, folder: &RemotePath) -> Vec<String> {
    let mut names: Vec<String> = provider
        .list_dir(folder)
        .expect("listing")
        .into_iter()
        .map(|entry| entry.path.file_name().to_string())
        .filter(|name| name != "." && name != "..")
        .collect();
    names.sort();
    names
}

/// A remote file's contents, by downloading it into `local`.
fn remote_bytes(provider: &OpenSshSftpListingProvider, file: &RemotePath, local: &Path) -> Vec<u8> {
    let back = local.join("fetched");
    provider
        .execute_operation(&FileOperationPlan::download(
            file.clone(),
            back.to_string_lossy(),
            ConflictPolicy::Overwrite,
        ))
        .unwrap_or_else(|error| panic!("download {}: {error}", file.as_str()));
    std::fs::read(&back).expect("fetched file")
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn sftp_copies_files_and_folders_on_the_server_and_moves_a_folder() {
    // What Remote files' Copy, Cut and Paste run: `cp` for a file, a walked
    // CopyTree for a folder, and a rename for a move.
    let profile = live_profile();
    let scratch = RemoteScratch::create(&profile);
    let local = LocalScratch::new("copy");
    let provider = sftp(&profile);

    let tree = local.0.join("site");
    std::fs::create_dir_all(tree.join("css/empty")).expect("local tree");
    std::fs::write(tree.join("index.html"), b"<h1>hi</h1>").expect("file");
    std::fs::write(tree.join("css/main.css"), b"body {}").expect("file");
    provider
        .execute_operation(
            &FileOperationPlan::upload(
                tree.to_string_lossy(),
                scratch.child("site"),
                ConflictPolicy::Overwrite,
            )
            .with_recursive(),
        )
        .expect("recursive upload");

    // One file, to a name with spaces.
    provider
        .execute_operation(&FileOperationPlan::copy(
            scratch.child("site/index.html"),
            scratch.child("site/index copy.html"),
        ))
        .expect("copy a file");
    assert_eq!(
        remote_bytes(&provider, &scratch.child("site/index copy.html"), &local.0),
        b"<h1>hi</h1>"
    );

    // A whole folder, empty subfolder included.
    let walked = walk_remote_tree(
        &scratch.child("site"),
        |directory| provider.list_dir(directory),
        &|| false,
    )
    .expect("walk")
    .expect("not cancelled");
    let plan = copy_tree_plan(scratch.child("site"), scratch.child("site copy"), walked)
        .expect("copy plan");
    provider.execute_operation(&plan).expect("copy a folder");
    assert_eq!(
        names_in(&provider, &scratch.child("site copy")),
        ["css", "index copy.html", "index.html"]
    );
    assert_eq!(
        names_in(&provider, &scratch.child("site copy/css")),
        ["empty", "main.css"]
    );
    assert_eq!(
        remote_bytes(
            &provider,
            &scratch.child("site copy/css/main.css"),
            &local.0
        ),
        b"body {}"
    );
    // The original is untouched.
    assert_eq!(
        names_in(&provider, &scratch.child("site")),
        ["css", "index copy.html", "index.html"]
    );

    // Copying onto a folder that already exists stops at its first mkdir,
    // before any file is written.
    let walked = walk_remote_tree(
        &scratch.child("site/css"),
        |directory| provider.list_dir(directory),
        &|| false,
    )
    .expect("walk")
    .expect("not cancelled");
    let onto_existing = copy_tree_plan(
        scratch.child("site/css"),
        scratch.child("site copy"),
        walked,
    )
    .expect("copy plan");
    assert!(provider.execute_operation(&onto_existing).is_err());
    assert_eq!(
        names_in(&provider, &scratch.child("site copy")),
        ["css", "index copy.html", "index.html"]
    );

    // A folder into itself is refused before anything runs.
    let walked = walk_remote_tree(
        &scratch.child("site"),
        |directory| provider.list_dir(directory),
        &|| false,
    )
    .expect("walk")
    .expect("not cancelled");
    assert!(copy_tree_plan(
        scratch.child("site"),
        scratch.child("site/css/site"),
        walked
    )
    .is_err());

    // Cut and Paste of a folder: a rename into another folder.
    provider
        .execute_operation(&FileOperationPlan::rename(
            scratch.child("site copy"),
            scratch.child("site/moved"),
            ConflictPolicy::FailIfExists,
        ))
        .expect("move a folder");
    assert_eq!(names_in(&provider, &scratch.path), ["site"]);
    assert_eq!(
        remote_bytes(
            &provider,
            &scratch.child("site/moved/css/main.css"),
            &local.0
        ),
        b"body {}"
    );
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn an_upload_that_cannot_promise_not_to_replace_a_file_is_refused() {
    // sftp's batch `put` overwrites without asking, so a fail-if-exists
    // upload is refused before it starts; the app asks about clashes from the
    // listing instead. The refusal must leave the remote file as it was.
    let profile = live_profile();
    let scratch = RemoteScratch::create(&profile);
    let local = LocalScratch::new("conflict");
    let provider = sftp(&profile);
    let first = local.0.join("first");
    let second = local.0.join("second");
    std::fs::write(&first, b"original").expect("file");
    std::fs::write(&second, b"replacement").expect("file");
    let target = scratch.child("note.txt");

    provider
        .execute_operation(&FileOperationPlan::upload(
            first.to_string_lossy(),
            target.clone(),
            ConflictPolicy::Overwrite,
        ))
        .expect("first upload");
    let refused = provider.execute_operation(&FileOperationPlan::upload(
        second.to_string_lossy(),
        target.clone(),
        ConflictPolicy::FailIfExists,
    ));
    assert!(refused.is_err(), "a fail-if-exists upload was attempted");
    let back = local.0.join("back");
    provider
        .execute_operation(&FileOperationPlan::download(
            target,
            back.to_string_lossy(),
            ConflictPolicy::Overwrite,
        ))
        .expect("download");
    assert_eq!(std::fs::read(&back).expect("file"), b"original");
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_cancelled_listing_stops_and_reports_cancelled() {
    let profile = live_profile();
    let provider = sftp(&profile);
    let cancel = AtomicBool::new(true);
    let listing = provider
        .list_dir_cancellable(&remote("/"), &cancel)
        .expect("a cancelled listing is not an error");
    assert!(listing.is_none());

    let cancel = AtomicBool::new(false);
    let (home, entries) = provider
        .home_listing_cancellable(&cancel)
        .expect("home listing")
        .expect("not cancelled");
    assert!(home.as_str().starts_with('/'));
    assert!(!entries.is_empty() || home.as_str() != "/");
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn the_shared_connection_carries_sftp_and_closes_when_stopped() {
    let profile = live_profile();
    // Control sockets need a short path (the kernel caps it at 108 bytes),
    // which a nested temp directory can exceed.
    let runtime = LocalScratch(PathBuf::from(format!("/tmp/oxl-{}", std::process::id())));
    std::fs::create_dir_all(&runtime.0).expect("runtime dir");
    let control = openxterm::control_master::prepare(
        Some(&runtime.0),
        &openxterm::control_master::destination_discriminator(&profile),
    )
    .expect("control path");
    let master = SshCommand::master_argv(&profile, Some(&control))
        .expect("master argv")
        .expect("multiplexing available");
    let mut child = Command::new(&master[0])
        .args(&master[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start master");

    let check = SshCommand::master_check_argv(&profile, Some(&control))
        .expect("check argv")
        .expect("check");
    let master_up = || {
        Command::new(&check[0])
            .args(&check[1..])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    assert!(
        wait_until(Duration::from_secs(20), master_up),
        "master never came up"
    );

    let plan = SftpConnectionPlan::from_profile_multiplexed(&profile, Some(&control))
        .expect("multiplexed sftp plan");
    let started = Instant::now();
    let home = OpenSshSftpListingProvider::new(plan)
        .resolve_home_dir()
        .expect("sftp over the shared connection");
    assert!(home.as_str().starts_with('/'));
    eprintln!("sftp over the shared connection: {:?}", started.elapsed());

    let stop = SshCommand::master_stop_argv(&profile, Some(&control))
        .expect("stop argv")
        .expect("stop");
    assert!(Command::new(&stop[0])
        .args(&stop[1..])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("ssh -O stop")
        .success());
    assert!(
        wait_until(Duration::from_secs(10), || !master_up()),
        "master still answering after stop"
    );
    let _ = child.kill();
    let _ = child.wait();
    let socket_dir = Path::new(&control).parent().expect("socket dir");
    assert!(
        std::fs::read_dir(socket_dir)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(true),
        "control socket left behind in {}",
        socket_dir.display()
    );
}

/// The `ssh` processes this test process started that are still alive (or
/// unreaped), by PID, read from `/proc`. After a tunnel's teardown there must
/// be none: an `ssh -N` left behind keeps forwarding with nothing to stop it.
fn ssh_children() -> Vec<u32> {
    let me = std::process::id();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
                return false;
            };
            // `pid (comm) state ppid ...`; comm may hold spaces, so split at
            // the last parenthesis.
            let Some((head, rest)) = stat.rsplit_once(')') else {
                return false;
            };
            let comm = head.split_once('(').map(|(_, comm)| comm).unwrap_or("");
            let ppid = rest
                .split_whitespace()
                .nth(1)
                .and_then(|p| p.parse::<u32>().ok());
            comm == "ssh" && ppid == Some(me)
        })
        .collect()
}

/// Start a profile's tunnel the way the app does: its `tunnel_argv`, no
/// terminal, stderr kept for the reason it ends.
fn spawn_tunnel(profile: &SessionProfile) -> std::process::Child {
    let argv = SshCommand::tunnel_argv(profile).expect("tunnel argv");
    Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start tunnel")
}

/// Tear a tunnel down as the app does (kill, then reap) and check nothing of
/// it is left.
fn teardown(mut child: std::process::Child) {
    let pid = child.id();
    let _ = child.kill();
    let _ = child.wait();
    assert!(
        !std::path::Path::new(&format!("/proc/{pid}")).exists(),
        "tunnel ssh {pid} still exists after teardown"
    );
    assert_eq!(ssh_children(), Vec::<u32>::new(), "orphan ssh processes");
}

/// Run `command` on the server through a fresh `ssh` and return its output.
/// Without the profile's forwards: a probe that asked for the same `-R`
/// would bring up the very port it was checking had gone.
fn run_remote(profile: &SessionProfile, command: &str) -> std::process::Output {
    let probe = SessionProfile {
        port_forwards: Vec::new(),
        ..profile.clone()
    };
    let mut argv = SshCommand::from_profile(&probe)
        .expect("ssh argv")
        .argv()
        .to_vec();
    argv.push(command.to_string());
    Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .output()
        .expect("ssh")
}

/// A high port that is probably free, varied per run: the server's ports
/// cannot be probed from here, so a taken one is retried by the caller.
fn guess_port(attempt: u32) -> u16 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .subsec_nanos();
    41_000 + ((nanos / 1000 + attempt * 7919) % 18_000) as u16
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_standalone_tunnel_forwards_and_its_port_closes_when_it_ends() {
    let mut profile = live_profile();
    let port = {
        let probe = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("free port");
        probe.local_addr().expect("address").port()
    };
    profile.port_forwards = vec![PortForward::local(port, "127.0.0.1", 22)];
    let child = spawn_tunnel(&profile);
    let loopback = Ipv4Addr::LOCALHOST.into();
    assert!(
        wait_until(Duration::from_secs(20), || port_is_listening(
            loopback, port
        )),
        "forward never listened"
    );

    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::new(loopback, port), Duration::from_secs(5))
            .expect("connect through the tunnel");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    let mut banner = [0u8; 8];
    stream.read_exact(&mut banner).expect("banner");
    assert_eq!(&banner[..4], b"SSH-", "the far end is not an SSH server");
    drop(stream);

    teardown(child);
    assert!(
        wait_until(Duration::from_secs(5), || !port_is_listening(
            loopback, port
        )),
        "forward still listening after its ssh ended"
    );
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_forward_on_a_taken_port_ends_the_tunnel_with_a_reason() {
    let mut profile = live_profile();
    let holder = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("taken port");
    let port = holder.local_addr().expect("address").port();
    profile.port_forwards = vec![PortForward::local(port, "127.0.0.1", 22)];
    let argv = SshCommand::tunnel_argv(&profile).expect("tunnel argv");
    let output = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .output()
        .expect("run tunnel");
    assert!(!output.status.success(), "tunnel stayed up on a taken port");
    let lines: Vec<String> = String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(
        openxterm::controllers::tunnel_supervisor::ssh_failure_reason(&lines),
        Some(format!(
            "port {port} on this computer is already in use by another program"
        )),
        "stderr was: {lines:#?}"
    );
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_remote_forward_carries_the_servers_connection_back_here() {
    // -R: a port on the server's own loopback reaches a listener here. The
    // listener answers with a word the server-side connection must read.
    let mut profile = live_profile();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("local listener");
    let local_port = listener.local_addr().expect("address").port();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            use std::io::Write;
            let _ = stream.write_all(b"HELLO");
        }
    });

    // The server's free ports cannot be listed from here; a taken one ends
    // the tunnel at once (ExitOnForwardFailure), so try another.
    let mut up = None;
    for attempt in 0..5 {
        let remote_port = guess_port(attempt);
        profile.port_forwards = vec![PortForward::remote(remote_port, "127.0.0.1", local_port)];
        let mut child = spawn_tunnel(&profile);
        std::thread::sleep(Duration::from_secs(4));
        if matches!(child.try_wait(), Ok(None)) {
            up = Some((child, remote_port));
            break;
        }
        let _ = child.wait();
    }
    let (child, remote_port) = up.expect("no free port for the remote forward in five tries");

    let output = run_remote(
        &profile,
        &format!("bash -c 'exec 3<>/dev/tcp/127.0.0.1/{remote_port} && head -c 5 <&3'"),
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "HELLO",
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    teardown(child);
    // And the server's end goes with it, once sshd has seen the client
    // leave.
    assert!(
        wait_until(Duration::from_secs(15), || {
            let after = run_remote(
                &profile,
                &format!(
                    "bash -c 'exec 3<>/dev/tcp/127.0.0.1/{remote_port}' 2>/dev/null \
                     && echo open || echo closed"
                ),
            );
            String::from_utf8_lossy(&after.stdout).trim() == "closed"
        }),
        "the server still listens on {remote_port} after the tunnel ended"
    );
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_dynamic_forward_is_a_socks_proxy_through_the_server() {
    // -D: a SOCKS5 proxy here whose connections are made from the server.
    // Asked for the server's own 127.0.0.1:22, it must hand back an SSH
    // banner.
    use std::io::Write;
    let mut profile = live_profile();
    let port = {
        let probe = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("free port");
        probe.local_addr().expect("address").port()
    };
    profile.port_forwards = vec![PortForward::dynamic(port)];
    let child = spawn_tunnel(&profile);
    let loopback = Ipv4Addr::LOCALHOST.into();
    assert!(
        wait_until(Duration::from_secs(20), || port_is_listening(
            loopback, port
        )),
        "SOCKS port never listened"
    );

    let mut socks =
        TcpStream::connect_timeout(&SocketAddr::new(loopback, port), Duration::from_secs(5))
            .expect("connect to the SOCKS port");
    socks
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    // Version 5, one method: no authentication.
    socks.write_all(&[5, 1, 0]).expect("greeting");
    let mut choice = [0u8; 2];
    socks.read_exact(&mut choice).expect("method");
    assert_eq!(choice, [5, 0]);
    // CONNECT to IPv4 127.0.0.1, port 22, as the server sees it.
    socks
        .write_all(&[5, 1, 0, 1, 127, 0, 0, 1, 0, 22])
        .expect("connect request");
    let mut reply = [0u8; 10];
    socks.read_exact(&mut reply).expect("connect reply");
    assert_eq!(reply[..2], [5, 0], "SOCKS connect refused: {reply:?}");
    let mut banner = [0u8; 4];
    socks.read_exact(&mut banner).expect("banner");
    assert_eq!(&banner, b"SSH-");
    drop(socks);

    teardown(child);
    assert!(
        wait_until(Duration::from_secs(5), || !port_is_listening(
            loopback, port
        )),
        "SOCKS port still listening after its ssh ended"
    );
}

/// The live host as `ssh` resolves it from the user's config: (address,
/// user, port, identity file). `ssh-keyscan` reads no config, and the
/// isolated runs below read none either, so they need these spelled out.
fn resolved_host() -> (String, String, u16, Option<String>) {
    let host = live_profile().host;
    let output = Command::new("ssh")
        .args(["-G", &host])
        .stdin(Stdio::null())
        .output()
        .expect("ssh -G");
    let text = String::from_utf8_lossy(&output.stdout);
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("{name} ")))
            .map(str::to_string)
    };
    let home = std::env::var("HOME").unwrap_or_default();
    (
        field("hostname").expect("hostname"),
        field("user").expect("user"),
        field("port")
            .and_then(|port| port.parse().ok())
            .unwrap_or(22),
        field("identityfile").map(|path| path.replacen('~', &home, 1)),
    )
}

/// What `ssh-keyscan` reports for the live host, run as the app runs it.
fn keyscan(host: &str, port: u16) -> String {
    let argv = openxterm::host_keys::keyscan_argv(host, port);
    let output = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .output()
        .expect("ssh-keyscan");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Run `true` on the live host through the app's own ssh argv, isolated
/// from the user's setup: no config file, `known_hosts` the given file
/// only, no agent, and nothing that could prompt. Returns ssh's stderr
/// lines and whether it succeeded.
fn isolated_login(
    profile: &SessionProfile,
    known_hosts: &Path,
    extra: &[&str],
) -> (bool, Vec<String>) {
    let mut argv = SshCommand::from_profile(profile)
        .expect("ssh argv")
        .argv()
        .to_vec();
    let known = format!("UserKnownHostsFile={}", known_hosts.display());
    let mut isolation: Vec<String> = [
        "-F",
        "/dev/null",
        "-o",
        known.as_str(),
        "-o",
        "GlobalKnownHostsFile=/dev/null",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "BatchMode=yes",
        "-o",
        "IdentitiesOnly=yes",
        "-o",
        "ConnectTimeout=10",
    ]
    .iter()
    .chain(extra)
    .map(|arg| arg.to_string())
    .collect();
    argv.splice(1..1, isolation.drain(..));
    argv.push("true".to_string());
    let output = Command::new(&argv[0])
        .args(&argv[1..])
        .env_remove("SSH_AUTH_SOCK")
        .stdin(Stdio::null())
        .output()
        .expect("ssh");
    let lines = String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    (output.status.success(), lines)
}

/// The live host as a saved session would hold it, signing in with the
/// given key file.
fn isolated_profile(identity: Option<String>) -> SessionProfile {
    let (host, user, port, _) = resolved_host();
    SessionProfile {
        name: "live-isolated".to_string(),
        host,
        port,
        username: user,
        auth_method: openxterm::sessions::AuthMethod::IdentityFile,
        identity_file: identity,
        ..SessionProfile::default()
    }
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_host_whose_key_changed_is_refused_before_connecting_and_by_ssh() {
    let (host, _, port, identity) = resolved_host();
    let local = LocalScratch::new("hostkey");
    let scanned = keyscan(&host, port);
    assert!(
        scanned.contains(" ssh-ed25519 "),
        "the host presents no ed25519 key: {scanned}"
    );

    // Control: with the keys the host really presents, the app allows the
    // connect and an isolated login succeeds, so what fails below fails for
    // the key alone.
    let trusted = local.0.join("trusted_known_hosts");
    std::fs::write(&trusted, &scanned).expect("known_hosts");
    let report = openxterm::host_keys::preconnect_report(&scanned, &scanned, &host, port);
    assert!(openxterm::host_keys::preconnect_decision(&report).allows_connection());
    let (ok, lines) = isolated_login(&isolated_profile(identity.clone()), &trusted, &[]);
    assert!(ok, "control login failed: {lines:#?}");

    // A different ed25519 key stored for the host: what a man in the middle
    // (or an unannounced rekey) looks like.
    let keygen = local.0.join("wrong");
    assert!(Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&keygen)
        .status()
        .expect("ssh-keygen")
        .success());
    let wrong_key = std::fs::read_to_string(keygen.with_extension("pub")).expect("key");
    let mut fields = wrong_key.split_whitespace();
    let (algorithm, key) = (fields.next().expect("type"), fields.next().expect("key"));
    let pattern = if port == 22 {
        host.clone()
    } else {
        format!("[{host}]:{port}")
    };
    let known = format!("{pattern} {algorithm} {key}\n");

    // The app's pre-connect check refuses, in its own words.
    let report = openxterm::host_keys::preconnect_report(&scanned, &known, &host, port);
    assert_eq!(
        openxterm::host_keys::preconnect_decision(&report),
        openxterm::host_keys::HostKeyDecision::BlockChangedKey
    );
    let warnings = openxterm::host_keys::blocking_warnings(&report);
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("REMOTE HOST IDENTIFICATION HAS CHANGED")),
        "{warnings:#?}"
    );

    // And ssh itself refuses, which the app reports the same way for a
    // tunnel and for a file transfer.
    let changed = local.0.join("changed_known_hosts");
    std::fs::write(&changed, &known).expect("known_hosts");
    let (ok, lines) = isolated_login(&isolated_profile(identity), &changed, &[]);
    assert!(!ok, "ssh connected despite a changed host key");
    assert_eq!(
        openxterm::controllers::tunnel_supervisor::ssh_failure_reason(&lines),
        Some("the server's host key could not be verified".to_string()),
        "stderr: {lines:#?}"
    );
    assert_eq!(
        openxterm::controllers::file_transfer::transfer_error_summary(&lines.join("\n")),
        "Host key verification failed"
    );
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn an_unknown_host_key_is_left_to_ssh_which_will_not_trust_it_silently() {
    // The pre-connect check lets an unknown key through on purpose: hashed
    // known_hosts entries cannot be matched, so "unknown" may be "trusted,
    // stored hashed" (see `preconnect_decision`). What stops an unknown host
    // is ssh itself; with nobody to ask, it must refuse rather than trust.
    let (host, _, port, identity) = resolved_host();
    let local = LocalScratch::new("unknownkey");
    let scanned = keyscan(&host, port);
    let report = openxterm::host_keys::preconnect_report(&scanned, "", &host, port);
    assert!(!report.is_empty());
    assert!(report
        .iter()
        .all(|state| matches!(state, openxterm::host_keys::HostKeyState::Unknown { .. })));
    assert!(openxterm::host_keys::preconnect_decision(&report).allows_connection());
    assert!(openxterm::host_keys::blocking_warnings(&report).is_empty());

    let empty = local.0.join("empty_known_hosts");
    std::fs::write(&empty, "").expect("known_hosts");
    let (ok, lines) = isolated_login(&isolated_profile(identity), &empty, &[]);
    assert!(!ok, "ssh trusted an unknown host key without asking");
    assert_eq!(
        openxterm::controllers::tunnel_supervisor::ssh_failure_reason(&lines),
        Some("the server's host key could not be verified".to_string()),
        "stderr: {lines:#?}"
    );
    // Nothing was written: the file stays empty.
    assert_eq!(std::fs::read_to_string(&empty).expect("read"), "");
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn rejected_credentials_end_with_the_servers_refusal() {
    // This one fails a login on purpose. Servers that guard against brute
    // force (fail2ban, sshguard, MaxStartups) count that against this
    // machine's address, and enough of them get it blocked from the server
    // for a while, so it runs only when asked for, and fails exactly once.
    if std::env::var("OPENXTERM_LIVE_AUTH_FAILURE").as_deref() != Ok("1") {
        eprintln!(
            "skipped: set OPENXTERM_LIVE_AUTH_FAILURE=1 to let this test fail one login \
             on the live host (see docs/development/live-ssh-tests.md)"
        );
        return;
    }
    let (host, _, port, _) = resolved_host();
    let local = LocalScratch::new("badkey");
    let trusted = local.0.join("known_hosts");
    std::fs::write(&trusted, keyscan(&host, port)).expect("known_hosts");

    // A key the server has never seen: a fresh one, with no agent to fall
    // back on and no way to prompt for a password.
    let stranger = local.0.join("stranger");
    assert!(Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&stranger)
        .status()
        .expect("ssh-keygen")
        .success());
    let profile = isolated_profile(Some(stranger.display().to_string()));
    let (ok, lines) = isolated_login(&profile, &trusted, &[]);
    assert!(!ok, "the server accepted a key it has never seen");
    let reason =
        openxterm::controllers::tunnel_supervisor::ssh_failure_reason(&lines).unwrap_or_default();
    assert!(
        reason.starts_with("the server refused the login: ")
            && reason.contains("Permission denied"),
        "reason: {reason}; stderr: {lines:#?}"
    );
    assert_eq!(
        openxterm::controllers::file_transfer::transfer_error_summary(&lines.join("\n")),
        "Permission denied"
    );
}

// --- Resilience: the shared connection dying under a listing or transfer ---

/// Every live process whose command line mentions `needle`. A test's control
/// socket path is unique, and every ssh, sftp and mux client of that
/// connection carries it, including an `sftp`'s own `ssh` child, which is
/// reparented away from this process if `sftp` dies first.
fn processes_mentioning(needle: &str) -> Vec<u32> {
    let me = std::process::id();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|&pid| pid != me)
        .filter(|pid| {
            // A zombie has an empty command line; it is gone in every sense
            // that matters once its parent reaps it.
            std::fs::read(format!("/proc/{pid}/cmdline"))
                .is_ok_and(|cmdline| String::from_utf8_lossy(&cmdline).contains(needle))
        })
        .collect()
}

fn signal(pid: u32, signal: i32) {
    // SAFETY: kill(2) on a process this test started.
    unsafe {
        libc::kill(pid as i32, signal);
    }
}

/// A unique, short control path for one test (the kernel caps socket paths
/// at 108 bytes) and the scratch directory that holds it.
fn control_for(profile: &SessionProfile, tag: &str) -> (LocalScratch, String) {
    let runtime = LocalScratch(PathBuf::from(format!(
        "/tmp/oxl-{}-{tag}",
        std::process::id()
    )));
    std::fs::create_dir_all(&runtime.0).expect("runtime dir");
    let control = openxterm::control_master::prepare(
        Some(&runtime.0),
        &openxterm::control_master::destination_discriminator(profile),
    )
    .expect("control path");
    (runtime, control)
}

/// A shared connection a test started. Under `ControlPersist` the `ssh` that
/// was spawned forks the real master into the background, so the master is
/// found by asking it (`ssh -O check` reports its pid). Dropping this kills
/// that process, so a failed assertion cannot leave one running.
struct Master {
    pid: u32,
    spawned: std::process::Child,
}

impl Drop for Master {
    fn drop(&mut self) {
        signal(self.pid, libc::SIGKILL);
        let _ = self.spawned.kill();
        let _ = self.spawned.wait();
    }
}

/// The master's pid, from `ssh -O check`'s "Master running (pid=N)".
fn master_pid(profile: &SessionProfile, control: &str) -> Option<u32> {
    let check = SshCommand::master_check_argv(profile, Some(control))
        .expect("check argv")
        .expect("check");
    let output = Command::new(&check[0])
        .args(&check[1..])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stderr);
    text.split("(pid=").nth(1)?.split(')').next()?.parse().ok()
}

/// Start the shared connection as the app does, with `extra` options placed
/// first (OpenSSH keeps the first value of an option), and wait until it
/// answers.
fn start_master(profile: &SessionProfile, control: &str, extra: &[&str]) -> Master {
    let mut argv = SshCommand::master_argv(profile, Some(control))
        .expect("master argv")
        .expect("multiplexing available");
    for (offset, option) in extra.iter().enumerate() {
        argv.insert(1 + offset, option.to_string());
    }
    let spawned = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start master");
    let mut pid = None;
    let up = wait_until(Duration::from_secs(20), || {
        pid = master_pid(profile, control);
        pid.is_some()
    });
    assert!(up, "the shared connection never came up");
    Master {
        pid: pid.expect("master pid"),
        spawned,
    }
}

/// How far the `sftp` using `control` has read into `file`, from its open
/// descriptor's position in /proc.
fn upload_position(control: &str, file: &Path) -> Option<u64> {
    processes_mentioning(control).into_iter().find_map(|pid| {
        let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        // `sftp` or a path to it (a wrapper on PATH execs it by full path).
        let program = cmdline.split(|&byte| byte == 0).next()?;
        if !(program == b"sftp" || program.ends_with(b"/sftp")) {
            return None;
        }
        std::fs::read_dir(format!("/proc/{pid}/fd"))
            .ok()?
            .flatten()
            .find(|fd| std::fs::read_link(fd.path()).is_ok_and(|target| target == file))
            .and_then(|fd| {
                let info = std::fs::read_to_string(format!(
                    "/proc/{pid}/fdinfo/{}",
                    fd.file_name().to_str()?
                ))
                .ok()?;
                info.lines()
                    .find_map(|line| line.strip_prefix("pos:"))?
                    .trim()
                    .parse()
                    .ok()
            })
    })
}

fn multiplexed(profile: &SessionProfile, control: &str) -> OpenSshSftpListingProvider {
    OpenSshSftpListingProvider::new(
        SftpConnectionPlan::from_profile_multiplexed(profile, Some(control))
            .expect("multiplexed sftp plan"),
    )
}

fn nothing_left(control: &str) {
    assert!(
        wait_until(Duration::from_secs(5), || processes_mentioning(control)
            .is_empty()),
        "left behind: {:?}",
        processes_mentioning(control)
    );
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_listing_still_works_after_its_shared_connection_died() {
    let profile = live_profile();
    let (_runtime, control) = control_for(&profile, "dead");
    let master = start_master(&profile, &control, &[]);
    signal(master.pid, libc::SIGKILL);
    assert!(wait_until(Duration::from_secs(5), || master_pid(
        &profile, &control
    )
    .is_none()));
    drop(master);

    // A killed master leaves its socket file behind; the listing must notice
    // nothing answers there and connect on its own.
    let started = Instant::now();
    let home = multiplexed(&profile, &control)
        .resolve_home_dir()
        .expect("a listing falls back to its own connection");
    assert!(home.as_str().starts_with('/'));
    eprintln!(
        "listing with a dead shared connection: {:?}",
        started.elapsed()
    );
    nothing_left(&control);
}

#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_transfer_cut_off_by_its_shared_connection_dying_fails_promptly() {
    let profile = live_profile();
    let scratch = RemoteScratch::create(&profile);
    let local = LocalScratch::new("cutoff");
    let big = local.0.join("big.bin");
    // Large enough to still be uploading when the connection is killed.
    let mut file = std::fs::File::create(&big).expect("local file");
    let chunk: Vec<u8> = (0..1024 * 1024).map(|i| (i * 7 % 251) as u8).collect();
    for _ in 0..256 {
        std::io::Write::write_all(&mut file, &chunk).expect("write");
    }
    drop(file);

    let (_runtime, control) = control_for(&profile, "cut");
    let master = start_master(&profile, &control, &[]);
    let provider = multiplexed(&profile, &control);
    let upload = FileOperationPlan::upload(
        big.to_string_lossy().into_owned(),
        scratch.child("big.bin"),
        ConflictPolicy::Overwrite,
    );
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(provider.execute_operation(&upload));
    });
    // Cut it once the upload is provably part-way, whatever the link's
    // speed: sftp's read position in the file is past the start and short of
    // the end (read from /proc, so no second connection is needed to look).
    let size = std::fs::metadata(&big).expect("size").len();
    let mut seen_at = 0;
    let in_flight = wait_until(Duration::from_secs(20), || {
        seen_at = upload_position(&control, &big).unwrap_or(0);
        seen_at > 0 && seen_at < size
    });
    assert!(
        in_flight && rx.try_recv().is_err(),
        "never caught the upload part-way (last read position {seen_at} of {size})"
    );
    signal(master.pid, libc::SIGKILL);
    let cut = Instant::now();
    let result = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("the upload hung after its connection died");
    let error = result.expect_err("an upload cut off part-way reported success");
    eprintln!(
        "upload failed {:?} after its connection died: {error}",
        cut.elapsed()
    );
    // And the transfers panel says so in words.
    assert_eq!(
        openxterm::controllers::file_transfer::transfer_error_summary(&error.to_string()),
        "Connection lost"
    );
    drop(master);
    nothing_left(&control);

    // And the next operation recovers on its own connection.
    let names = names_in(&multiplexed(&profile, &control), &scratch.path);
    assert!(names.len() <= 1, "{names:?}");
}

/// A network that stops answering without closing anything (a dropped Wi-Fi
/// link, a peer that vanished) is the case that hangs. Simulated by freezing
/// the `nc` the shared connection runs through.
#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_stalled_network_cancels_promptly_and_keepalive_ends_the_connection() {
    // The app's own default keepalive, not a test override: without one, a
    // listing here did not return at all (it waits for TCP's timeout).
    let profile = live_profile();
    assert_eq!(profile.keepalive_seconds, None);
    let (_runtime, control) = control_for(&profile, "stall");
    // The proxy is started by the spawned ssh, which forks the master away,
    // so it is reparented and cannot be found by parentage: it is the nc
    // that appears when the master starts.
    // Command lines in /proc separate arguments with NUL.
    let netcats = || processes_mentioning("nc\0");
    let before = netcats();
    let master = start_master(&profile, &control, &["-o", "ProxyCommand=nc %h %p"]);
    let mut nc = None;
    assert!(
        wait_until(Duration::from_secs(5), || {
            nc = netcats()
                .into_iter()
                .filter(|pid| !before.contains(pid))
                .find(|pid| {
                    std::fs::read(format!("/proc/{pid}/cmdline"))
                        .is_ok_and(|cmdline| cmdline.starts_with(b"nc\0"))
                });
            nc.is_some()
        }),
        "no nc under the shared connection"
    );
    let nc = nc.expect("nc pid");
    multiplexed(&profile, &control)
        .resolve_home_dir()
        .expect("works before the stall");

    signal(nc, libc::SIGSTOP);

    // Cancel: prompt, whatever the network is doing.
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();
    {
        let provider = multiplexed(&profile, &control);
        let cancel = cancel.clone();
        std::thread::spawn(move || {
            let _ = tx.send(provider.list_dir_cancellable(&remote("/"), &cancel));
        });
    }
    std::thread::sleep(Duration::from_millis(500));
    let asked = Instant::now();
    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    let outcome = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("cancelling a stalled listing did not return");
    assert!(matches!(outcome, Ok(None)), "{outcome:?}");
    eprintln!("stalled listing cancelled in {:?}", asked.elapsed());

    // Not cancelled: keepalive notices the dead peer and ends the shared
    // connection, and the listing does not wait out TCP's own timeout. It
    // either fails with that reason or, having lost the shared connection,
    // completes over one of its own; either way it returns, and promptly.
    let (tx, rx) = std::sync::mpsc::channel();
    {
        let provider = multiplexed(&profile, &control);
        std::thread::spawn(move || {
            let _ = tx.send(provider.list_dir_cancellable(&remote("/"), &AtomicBool::new(false)));
        });
    }
    let stalled = Instant::now();
    let outcome = rx
        // BACKGROUND_KEEPALIVE_SECONDS × 3, plus reconnecting.
        .recv_timeout(Duration::from_secs(90))
        .expect("a listing over a stalled network hung past keepalive");
    eprintln!(
        "stalled listing returned after {:?}: {}",
        stalled.elapsed(),
        match &outcome {
            Ok(Some(entries)) => format!("recovered, {} entries", entries.len()),
            Ok(None) => "cancelled".to_string(),
            Err(error) => format!("failed: {error}"),
        }
    );
    assert!(!matches!(outcome, Ok(None)));
    let master_pid_was = master.pid;
    assert!(
        wait_until(Duration::from_secs(10), || {
            !Path::new(&format!("/proc/{master_pid_was}")).exists()
        }),
        "the shared connection outlived its dead peer"
    );

    signal(nc, libc::SIGKILL);
    drop(master);
    nothing_left(&control);
    // Recovered: the next listing makes its own connection.
    multiplexed(&profile, &control)
        .resolve_home_dir()
        .expect("recovers after the stall");
    nothing_left(&control);
}

/// What the server says about the connection a command arrived on:
/// `$SSH_CONNECTION` is "client-address client-port server-address
/// server-port".
fn client_address_seen(profile: &SessionProfile) -> String {
    let mut argv = SshCommand::from_profile(profile)
        .expect("ssh argv")
        .argv()
        .to_vec();
    argv.push("echo jumped:$SSH_CONNECTION".to_string());
    let output = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .output()
        .expect("ssh");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text.lines()
        .find_map(|line| line.strip_prefix("jumped:"))
        .and_then(|connection| connection.split_whitespace().next())
        .expect("SSH_CONNECTION")
        .to_string()
}

/// A session through a jump host (`-J`): the terminal's ssh and an SFTP
/// listing both reach the destination by way of the jump host, which the
/// destination sees as where the connection comes from. The live host is
/// used as its own jump host, so no second server is needed.
#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn a_session_through_a_jump_host_arrives_from_the_jump_host() {
    let profile = live_profile();
    let direct = client_address_seen(&profile);

    let jumped = profile.clone().with_jump_host(live_profile());
    let via_jump = client_address_seen(&jumped);
    assert_ne!(
        via_jump, direct,
        "the jumped connection should arrive from the jump host, not from here"
    );
    eprintln!("direct from {direct}, through the jump host from {via_jump}");

    let home = OpenSshSftpListingProvider::new(
        SftpConnectionPlan::from_profile(&jumped).expect("sftp plan with a jump host"),
    )
    .resolve_home_dir()
    .expect("sftp through the jump host");
    assert!(home.as_str().starts_with('/'));
}

/// Glob characters in a name are literal. OpenSSH's sftp escapes `*`, `?` and
/// `[` inside double quotes, and every name holding one is quoted, so deleting
/// `a[1].txt` must not take `a1.txt`, and `star*.txt` must not take `star1.txt`.
#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn sftp_treats_glob_characters_in_names_literally() {
    let profile = live_profile();
    let scratch = RemoteScratch::create(&profile);
    let local = LocalScratch::new("globs");
    let provider = sftp(&profile);

    let names = [
        "a[1].txt",
        "a1.txt",
        "star*.txt",
        "star1.txt",
        "what?.txt",
        "whatx.txt",
    ];
    for name in names {
        let source = local.0.join(name.replace(['[', ']', '*', '?'], "_"));
        std::fs::write(&source, name).expect("local file");
        provider
            .execute_operation(&FileOperationPlan::upload(
                source.to_string_lossy(),
                scratch.child(name),
                ConflictPolicy::Overwrite,
            ))
            .expect("upload");
    }

    let back = local.0.join("back.txt");
    provider
        .execute_operation(&FileOperationPlan::download(
            scratch.child("star*.txt"),
            back.to_string_lossy(),
            ConflictPolicy::Overwrite,
        ))
        .expect("download");
    assert_eq!(
        std::fs::read_to_string(&back).expect("downloaded"),
        "star*.txt"
    );

    for name in ["a[1].txt", "star*.txt", "what?.txt"] {
        provider
            .execute_operation(&FileOperationPlan::delete(scratch.child(name)))
            .expect("delete");
    }
    let mut left = names_in(&provider, &scratch.path);
    left.sort();
    assert_eq!(left, ["a1.txt", "star1.txt", "whatx.txt"]);
}

/// The X11 probe's command survives the real shell and gets an answer back:
/// both markers, read into a server-side verdict rather than a connection
/// failure. The test server has neither xauth nor forwarding on, so which
/// of those two it reports depends on the image; either is a real answer.
#[test]
#[ignore = "needs OPENXTERM_LIVE_HOST"]
fn the_x11_probe_reads_the_servers_answer() {
    use openxterm::controllers::x11_probe::{verdict, X11Verdict};
    let profile = live_profile();
    let argv = openxterm::ssh::SshCommand::x11_probe_argv(&profile, None).expect("argv");
    let output = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("ssh runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    // A display name on this side, so the verdict is about the server.
    let found = verdict(Some(":0"), &stdout, &stderr);
    eprintln!("x11 probe verdict: {found:?}");
    assert!(
        matches!(
            found,
            X11Verdict::NoXauth | X11Verdict::ServerRefuses | X11Verdict::Works(_)
        ),
        "{found:?}\nstdout: {stdout}\nstderr: {stderr}"
    );
}
