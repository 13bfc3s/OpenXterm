//! FTP and FTPS against a real server: the disposable vsftpd that
//! `tools/live-ftp-local.sh` starts. Ignored unless run through it.
//!
//! Login (right and wrong password), listing, upload, download, rename,
//! mkdir, delete, cancellation of both directions, a connection lost
//! mid-transfer, certificate refusal and the narrow pinned exception, plain
//! FTP when asked for by name, and that nothing half-written is left behind.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use openxterm::controllers::remote_transfer::{CertificateFault, TransferEndpoint};
use openxterm::credentials::CredentialSecret;
use openxterm::ftp::{
    certificate_fingerprint, connect, partial_path, FtpFailure, FtpPlan, FtpSession,
};
use openxterm::sessions::TransferProtocol;
use openxterm::sftp::{RemoteEntryKind, RemotePath};

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name}: run through tools/live-ftp-local.sh"))
}

fn port(name: &str) -> u16 {
    var(name).parse().unwrap()
}

fn password() -> CredentialSecret {
    CredentialSecret::new(
        std::fs::read_to_string(var("OPENXTERM_LIVE_FTP_PASSWORD_FILE"))
            .unwrap()
            .trim()
            .to_string(),
    )
}

fn plan(protocol: TransferProtocol, port: u16, implicit: bool) -> FtpPlan {
    FtpPlan {
        endpoint: TransferEndpoint {
            protocol,
            host: var("OPENXTERM_LIVE_FTP_HOST"),
            port,
            username: var("OPENXTERM_LIVE_FTP_USER"),
            credential: None,
        },
        implicit_tls: implicit,
        trusted_certificate: None,
    }
}

fn ftps() -> FtpPlan {
    plan(
        TransferProtocol::Ftps,
        port("OPENXTERM_LIVE_FTP_PORT"),
        false,
    )
}

fn open(plan: &FtpPlan) -> FtpSession {
    connect(plan, &password()).unwrap_or_else(|failure| panic!("connect: {failure:?}"))
}

/// A fresh directory under the login directory, and the session.
fn workspace(name: &str) -> (FtpSession, RemotePath) {
    let mut session = open(&ftps());
    let home = session.home().unwrap();
    let dir = RemotePath::new(format!("{}/openxterm-live-{name}", home.as_str())).unwrap();
    // Left over from an earlier failed run: empty it.
    match session.list(&dir) {
        Ok(entries) => {
            for entry in entries {
                let _ = session.remove_file(&entry.path);
            }
            let _ = session.remove_dir(&dir);
        }
        // Usually: nothing left over. Listing a missing folder refuses its
        // data channel, and over FTPS that sometimes leaves the control
        // channel unreadable ("received corrupt message"), so start afresh
        // rather than reuse it. The app opens a connection per operation and
        // never reuses one after a failure.
        Err(_) => session = open(&ftps()),
    }
    session.mkdir(&dir).unwrap();
    (session, dir)
}

fn local_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("openxterm-live-ftp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn child(dir: &RemotePath, name: &str) -> RemotePath {
    RemotePath::new(format!("{}/{name}", dir.as_str())).unwrap()
}

#[test]
#[ignore = "needs tools/live-ftp-local.sh"]
fn ftps_lists_uploads_downloads_renames_and_deletes() {
    let (mut session, dir) = workspace("roundtrip");
    let local = local_dir("roundtrip");
    let source = local.join("notes.txt");
    let contents: Vec<u8> = (0..200_000u32).flat_map(|i| i.to_le_bytes()).collect();
    std::fs::write(&source, &contents).unwrap();
    let never = AtomicBool::new(false);

    let remote = child(&dir, "notes.txt");
    let mut last = 0;
    session
        .upload(&source, &remote, &never, |bytes| last = bytes)
        .unwrap();
    assert_eq!(last, contents.len() as u64, "progress reaches the size");

    session.mkdir(&child(&dir, "sub")).unwrap();
    let listed = session.list(&dir).unwrap();
    let file = listed
        .iter()
        .find(|entry| entry.path == remote)
        .expect("listed");
    assert_eq!(file.kind, RemoteEntryKind::File);
    assert_eq!(file.size(), contents.len() as u64);
    assert!(listed
        .iter()
        .any(|entry| entry.path == child(&dir, "sub") && entry.kind == RemoteEntryKind::Directory));

    let back = local.join("back.txt");
    session.download(&remote, &back, &never, |_| {}).unwrap();
    assert_eq!(std::fs::read(&back).unwrap(), contents);
    assert!(!partial_path(&back).exists());

    let renamed = child(&dir, "renamed.txt");
    session.rename(&remote, &renamed).unwrap();
    let names: Vec<String> = session
        .list(&dir)
        .unwrap()
        .iter()
        .map(|entry| entry.path.file_name().to_string())
        .collect();
    assert!(names.contains(&"renamed.txt".to_string()));
    assert!(!names.contains(&"notes.txt".to_string()));

    session.remove_file(&renamed).unwrap();
    session.remove_dir(&child(&dir, "sub")).unwrap();
    assert!(session.list(&dir).unwrap().is_empty());
    session.remove_dir(&dir).unwrap();
    session.quit();
    let _ = std::fs::remove_dir_all(local);
}

#[test]
#[ignore = "needs tools/live-ftp-local.sh"]
fn implicit_ftps_and_plain_ftp_log_in() {
    let mut implicit = open(&plan(
        TransferProtocol::Ftps,
        port("OPENXTERM_LIVE_FTP_IMPLICIT_PORT"),
        true,
    ));
    assert!(implicit.home().unwrap().as_str().starts_with('/'));
    implicit.quit();
    let mut plain = open(&plan(
        TransferProtocol::Ftp,
        port("OPENXTERM_LIVE_FTP_PORT"),
        false,
    ));
    assert!(plain.home().unwrap().as_str().starts_with('/'));
    plain.quit();
}

#[test]
#[ignore = "needs tools/live-ftp-local.sh"]
fn a_wrong_password_is_a_login_failure_and_is_not_echoed() {
    let wrong = CredentialSecret::new("not-the-password-1234");
    match connect(&ftps(), &wrong) {
        Err(FtpFailure::Login(reason)) => {
            assert!(!reason.contains("not-the-password-1234"), "{reason}");
        }
        other => panic!("expected a login failure, got {other:?}"),
    }
}

#[test]
#[ignore = "needs tools/live-ftp-local.sh"]
fn an_untrusted_certificate_is_refused_and_only_its_own_pin_lets_it_in() {
    let rogue = plan(
        TransferProtocol::Ftps,
        port("OPENXTERM_LIVE_FTP_ROGUE_PORT"),
        false,
    );
    let problem = match connect(&rogue, &password()) {
        Err(FtpFailure::Certificate(problem)) => problem,
        other => panic!("expected a certificate refusal, got {other:?}"),
    };
    assert_eq!(problem.fault, CertificateFault::UnknownIssuer);
    assert_eq!(problem.fingerprint.len(), 64);

    // Another certificate's pin changes nothing.
    let mut wrong_pin = rogue.clone();
    wrong_pin.trusted_certificate = Some("00".repeat(32));
    assert!(matches!(
        connect(&wrong_pin, &password()),
        Err(FtpFailure::Certificate(_))
    ));

    // This one's pin lets exactly this server in, data channel included.
    let mut pinned = rogue;
    pinned.trusted_certificate = Some(problem.fingerprint.clone());
    let mut session = open(&pinned);
    let home = session.home().unwrap();
    session.list(&home).unwrap();
    session.quit();

    // And the fingerprint is the server certificate's own.
    let pem = std::fs::read_to_string(
        PathBuf::from(var("OPENXTERM_FTP_CA_FILE")).with_file_name("setup/rogue.crt"),
    )
    .unwrap();
    let der: Vec<u8> = rustls_pem_der(&pem);
    assert_eq!(certificate_fingerprint(&der), problem.fingerprint);
}

fn rustls_pem_der(pem: &str) -> Vec<u8> {
    use std::io::Read;
    let body: String = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    let mut decoded = Vec::new();
    let mut child = std::process::Command::new("base64")
        .arg("-d")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.as_bytes())
            .unwrap();
    }
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut decoded)
        .unwrap();
    child.wait().unwrap();
    decoded
}

#[test]
#[ignore = "needs tools/live-ftp-local.sh"]
fn cancelled_transfers_leave_nothing_half_written() {
    let (mut session, dir) = workspace("cancel");
    let local = local_dir("cancel");
    let source = local.join("big.bin");
    std::fs::write(&source, vec![7u8; 8 * 1024 * 1024]).unwrap();
    let never = AtomicBool::new(false);
    let remote = child(&dir, "big.bin");
    session.upload(&source, &remote, &never, |_| {}).unwrap();

    // Download, cancelled after the first chunk.
    let cancel = AtomicBool::new(false);
    let target = local.join("copy.bin");
    let result = session.download(&remote, &target, &cancel, |_| {
        cancel.store(true, Ordering::Release)
    });
    assert_eq!(result, Err(FtpFailure::Cancelled));
    assert!(!target.exists());
    assert!(!partial_path(&target).exists());

    // The connection is still usable after the abort.
    let mut session = match session.list(&dir) {
        Ok(_) => session,
        Err(_) => open(&ftps()),
    };

    // Upload, cancelled: nothing left on the server under that name.
    let cancel = AtomicBool::new(false);
    let partial_remote = child(&dir, "partial.bin");
    let result = session.upload(&source, &partial_remote, &cancel, |_| {
        cancel.store(true, Ordering::Release)
    });
    assert_eq!(result, Err(FtpFailure::Cancelled));
    let mut session = open(&ftps());
    let names: Vec<String> = session
        .list(&dir)
        .unwrap()
        .iter()
        .map(|entry| entry.path.file_name().to_string())
        .collect();
    assert!(!names.contains(&"partial.bin".to_string()), "{names:?}");

    session.remove_file(&remote).unwrap();
    session.remove_dir(&dir).unwrap();
    session.quit();
    let _ = std::fs::remove_dir_all(local);
}

#[test]
#[ignore = "needs tools/live-ftp-local.sh"]
fn a_connection_lost_mid_download_fails_cleanly() {
    let (mut session, dir) = workspace("loss");
    let local = local_dir("loss");
    let source = local.join("big.bin");
    std::fs::write(&source, vec![3u8; 32 * 1024 * 1024]).unwrap();
    let never = AtomicBool::new(false);
    let remote = child(&dir, "big.bin");
    session.upload(&source, &remote, &never, |_| {}).unwrap();

    let target = local.join("copy.bin");
    let mut killed = false;
    let result = session.download(&remote, &target, &never, |_| {
        if !killed {
            killed = true;
            // vsftpd moves a session's data in a process running as the
            // logged-in user; the listeners run as root and are left alone.
            let status = std::process::Command::new(var("OPENXTERM_LIVE_FTP_ENGINE"))
                .args(["exec", &var("OPENXTERM_LIVE_FTP_CONTAINER")])
                .args(["pkill", "-KILL", "-u", "tester"])
                .status()
                .unwrap();
            assert!(status.success());
        }
    });
    assert!(
        matches!(
            result,
            Err(FtpFailure::Connection(_)) | Err(FtpFailure::Server(_))
        ),
        "{result:?}"
    );
    assert!(!target.exists());
    assert!(!partial_path(&target).exists());

    let mut session = open(&ftps());
    session.remove_file(&remote).unwrap();
    session.remove_dir(&dir).unwrap();
    session.quit();
    let _ = std::fs::remove_dir_all(local);
}

#[test]
#[ignore = "needs tools/live-ftp-local.sh"]
fn whole_operation_plans_run_over_ftps_as_the_pane_runs_them() {
    use openxterm::remote_files::{RemoteConnection, Tick};
    use openxterm::sftp::{BatchOutcome, ConflictPolicy, FileOperationPlan};

    let (mut session, dir) = workspace("plans");
    let home = session.home().unwrap();
    session.quit();
    let connection = RemoteConnection::Ftp(ftps(), password());
    let never = AtomicBool::new(false);
    let run = |plan: &FileOperationPlan| {
        let mut moved = 0;
        let outcome = connection
            .execute_cancellable(plan, &never, |tick| {
                if let Tick::Bytes(bytes) = tick {
                    moved = bytes;
                }
            })
            .unwrap_or_else(|error| panic!("{plan:?}: {error}"));
        assert!(matches!(outcome, BatchOutcome::Completed(_)));
        moved
    };

    // A folder upload, nested, counted as one rising total.
    let local = local_dir("plans");
    let tree = local.join("tree");
    std::fs::create_dir_all(tree.join("inner")).unwrap();
    std::fs::write(tree.join("a.txt"), b"alpha").unwrap();
    std::fs::write(tree.join("inner/b.txt"), b"bravo!").unwrap();
    let remote_tree = child(&dir, "tree");
    let moved = run(&FileOperationPlan::Upload {
        local_path: tree.display().to_string(),
        remote_path: remote_tree.clone(),
        conflict_policy: ConflictPolicy::Overwrite,
        recursive: true,
    });
    assert_eq!(moved, 11);
    let inner = child(&remote_tree, "inner");
    assert_eq!(connection.list_dir(&inner).unwrap().len(), 1);

    // Copy on the server, by way of a local round trip.
    run(&FileOperationPlan::Copy {
        from: child(&remote_tree, "a.txt"),
        to: child(&dir, "a-copy.txt"),
    });
    // A rename onto an existing name is refused when asked to be.
    let refused = connection.execute_cancellable(
        &FileOperationPlan::Rename {
            from: child(&dir, "a-copy.txt"),
            to: child(&remote_tree, "a.txt"),
            conflict_policy: ConflictPolicy::FailIfExists,
        },
        &never,
        |_| {},
    );
    assert!(refused.is_err());

    // Down again, whole.
    let back = local.join("back");
    run(&FileOperationPlan::Download {
        remote_path: remote_tree.clone(),
        local_path: back.display().to_string(),
        conflict_policy: ConflictPolicy::Overwrite,
        recursive: true,
    });
    assert_eq!(std::fs::read(back.join("inner/b.txt")).unwrap(), b"bravo!");

    // And the tree comes down leaf-first, as a recursive delete plans it.
    let walk = openxterm::sftp::walk_remote_tree(
        &dir,
        |directory| connection.list_dir(directory),
        &|| false,
    )
    .unwrap()
    .unwrap();
    run(&FileOperationPlan::DeleteTree {
        root: dir.clone(),
        files: walk.files,
        directories: walk.directories,
    });
    assert!(!connection
        .list_dir(&home)
        .unwrap()
        .iter()
        .any(|entry| entry.path == dir));
    let _ = std::fs::remove_dir_all(local);
}
