use std::path::PathBuf;

use openxterm::secure_storage::{
    open_private_append, replace_private_atomic_with, restrict_private_file, write_private_atomic,
    PrivateTempDir,
};

fn temp_path(test_name: &str) -> PathBuf {
    let directory = std::env::temp_dir()
        .join("openxterm-secure-storage-tests")
        .join(format!("{}-{test_name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    directory.join("state.json")
}

#[cfg(unix)]
#[test]
fn private_atomic_write_rejects_symlinked_ancestor_components() {
    use std::os::unix::fs::symlink;

    let root = temp_path("ancestor_symlink")
        .parent()
        .expect("test parent")
        .to_path_buf();
    let victim = root.with_file_name(format!(
        "{}-victim",
        root.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&victim);
    std::fs::create_dir_all(&root).expect("test root");
    std::fs::create_dir_all(&victim).expect("victim directory");
    symlink(&victim, root.join("redirect")).expect("ancestor symlink");

    let result = write_private_atomic(&root.join("redirect/nested/state.json"), b"secret");

    assert!(result.is_err());
    assert!(!victim.join("nested/state.json").exists());
}

#[cfg(unix)]
#[test]
fn private_append_rejects_symlinked_ancestor_components() {
    use std::os::unix::fs::symlink;

    let root = temp_path("append_ancestor_symlink")
        .parent()
        .expect("test parent")
        .to_path_buf();
    let victim = root.with_file_name(format!(
        "{}-victim",
        root.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&victim);
    std::fs::create_dir_all(&root).expect("test root");
    std::fs::create_dir_all(&victim).expect("victim directory");
    symlink(&victim, root.join("redirect")).expect("ancestor symlink");

    assert!(open_private_append(&root.join("redirect/nested/history.log")).is_err());
    assert!(!victim.join("nested/history.log").exists());
}

#[cfg(unix)]
#[test]
fn private_atomic_write_replaces_symlinks_without_touching_their_target() {
    use std::os::unix::fs::symlink;

    let path = temp_path("replace_symlink");
    std::fs::create_dir_all(path.parent().unwrap()).expect("test directory");
    let victim = path.with_file_name("victim");
    std::fs::write(&victim, b"keep me").expect("victim");
    symlink(&victim, &path).expect("state symlink");

    write_private_atomic(&path, b"new state").expect("secure write");

    assert_eq!(std::fs::read(&victim).expect("victim contents"), b"keep me");
    assert_eq!(std::fs::read(&path).expect("state contents"), b"new state");
    assert!(!std::fs::symlink_metadata(&path)
        .expect("state metadata")
        .file_type()
        .is_symlink());
}

#[cfg(unix)]
#[test]
fn private_append_refuses_a_symlink_and_preserves_its_target() {
    use std::io::Write;
    use std::os::unix::fs::symlink;

    let path = temp_path("append_symlink");
    std::fs::create_dir_all(path.parent().unwrap()).expect("test directory");
    let victim = path.with_file_name("victim");
    std::fs::write(&victim, b"keep me").expect("victim");
    symlink(&victim, &path).expect("history symlink");

    assert!(open_private_append(&path).is_err());
    assert_eq!(std::fs::read(&victim).expect("victim contents"), b"keep me");

    std::fs::remove_file(&path).expect("remove symlink");
    let mut file = open_private_append(&path).expect("private append file");
    file.write_all(b"history").expect("append");
    assert_eq!(std::fs::read(&path).expect("history contents"), b"history");
}

#[test]
fn failed_atomic_stream_preserves_the_previous_file() {
    use std::io::Write;

    let path = temp_path("failed_stream");
    write_private_atomic(&path, b"previous").expect("seed state");

    let result = replace_private_atomic_with(&path, |file| {
        file.write_all(b"partial")?;
        Err(std::io::Error::other("injected failure"))
    });

    assert!(result.is_err());
    assert_eq!(std::fs::read(&path).expect("state contents"), b"previous");
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap())
            .expect("state directory")
            .count(),
        1
    );
}

#[cfg(unix)]
#[test]
fn private_temp_directory_is_unique_private_and_removed_on_drop() {
    use std::os::unix::fs::PermissionsExt;

    let base = std::env::temp_dir().join(format!(
        "openxterm-private-temp-tests-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("base directory");

    let first_path;
    {
        let first = PrivateTempDir::create_in(&base, "edits").expect("first temp directory");
        let second = PrivateTempDir::create_in(&base, "edits").expect("second temp directory");
        first_path = first.path().to_path_buf();
        assert_ne!(first.path(), second.path());
        assert_eq!(
            std::fs::metadata(first.path())
                .expect("temp metadata")
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }
    assert!(!first_path.exists());
}

#[cfg(unix)]
#[test]
fn downloaded_file_restriction_rejects_symlinks_and_sets_private_mode() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let path = temp_path("restrict_download");
    std::fs::create_dir_all(path.parent().unwrap()).expect("directory");
    std::fs::write(&path, b"download").expect("download");
    restrict_private_file(&path).expect("restrict download");
    assert_eq!(
        std::fs::metadata(&path)
            .expect("download metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    let victim = path.with_file_name("victim-download");
    std::fs::write(&victim, b"victim").expect("victim");
    std::fs::remove_file(&path).expect("remove download");
    symlink(&victim, &path).expect("download symlink");
    assert!(restrict_private_file(&path).is_err());
}

#[cfg(unix)]
#[test]
fn downloaded_file_restriction_rejects_a_fifo_without_blocking() {
    use std::process::Command;
    use std::thread;
    use std::time::{Duration, Instant};

    const CHILD_ENV: &str = "OPENXTERM_RESTRICT_FIFO_CHILD";
    if std::env::var_os(CHILD_ENV).is_some() {
        assert!(restrict_private_file(std::path::Path::new("candidate")).is_err());
        return;
    }

    let directory = temp_path("restrict_fifo")
        .parent()
        .expect("test parent")
        .to_path_buf();
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("test directory");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        directory.join("candidate"),
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        0,
    )
    .expect("create fifo");

    let mut child = Command::new(std::env::current_exe().expect("test executable"))
        .arg("--exact")
        .arg("downloaded_file_restriction_rejects_a_fifo_without_blocking")
        .env(CHILD_ENV, "1")
        .current_dir(&directory)
        .spawn()
        .expect("run isolated child");
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(status) = child.try_wait().expect("poll isolated child") {
            assert!(status.success());
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("restrict_private_file blocked while opening a FIFO");
        }
        thread::sleep(Duration::from_millis(10));
    }
    std::fs::remove_dir_all(directory).expect("remove test directory");
}

/// A link only root controls - in a root-owned directory nobody else can
/// write - is followed. Fedora Silverblue's `/home -> /var/home` is one, and
/// refusing it meant nothing could be saved there. `/var/lock -> /run/lock`
/// is the same kind of link on most distributions; the test is skipped where
/// it is not.
#[cfg(unix)]
#[test]
fn a_root_controlled_symlink_on_the_way_is_followed() {
    use std::os::unix::fs::MetadataExt;

    let link = std::path::Path::new("/var/lock");
    let usable = std::fs::symlink_metadata(link)
        .is_ok_and(|meta| meta.file_type().is_symlink() && meta.uid() == 0)
        && std::fs::metadata("/var").is_ok_and(|meta| meta.uid() == 0 && meta.mode() & 0o022 == 0)
        && std::fs::canonicalize(link).is_ok_and(|real| {
            let probe = real.join(format!(".openxterm-probe-{}", std::process::id()));
            let writable = std::fs::create_dir(&probe).is_ok();
            let _ = std::fs::remove_dir(&probe);
            writable
        });
    if !usable {
        eprintln!("skipped: /var/lock is not a root-owned link to a writable directory");
        return;
    }
    let real = std::fs::canonicalize(link).expect("link target");
    let leaf = format!("openxterm-secure-storage-{}", std::process::id());

    let result = write_private_atomic(&link.join(&leaf).join("state.json"), b"saved");

    let written = std::fs::read(real.join(&leaf).join("state.json"));
    let _ = std::fs::remove_dir_all(real.join(&leaf));
    result.expect("a root-controlled link is followed");
    assert_eq!(written.expect("written through the link"), b"saved");
}

/// A shared directory such as `/tmp` is root-owned but writable by everyone,
/// so a link there could have been planted by anyone and stays refused.
#[cfg(unix)]
#[test]
fn a_symlink_in_a_world_writable_root_directory_is_still_refused() {
    use std::os::unix::fs::symlink;

    let tmp = std::path::Path::new("/tmp");
    let target = temp_path("world_writable_target")
        .parent()
        .expect("test parent")
        .to_path_buf();
    std::fs::create_dir_all(&target).expect("target");
    let link = tmp.join(format!("openxterm-planted-{}", std::process::id()));
    let _ = std::fs::remove_file(&link);
    symlink(&target, &link).expect("planted link");

    let result = write_private_atomic(&link.join("state.json"), b"secret");

    let _ = std::fs::remove_file(&link);
    assert!(result.is_err());
    assert!(!target.join("state.json").exists());
}

/// A run that crashed leaves its staging folder; the next start removes it
/// when it is empty, and keeps one that still holds files (possibly edits
/// never uploaded) or that belongs to a process still running.
#[cfg(unix)]
#[test]
fn a_start_sweeps_empty_staging_folders_left_by_ended_runs() {
    let base = temp_path("sweep");
    // No process has this id: Linux pids stay far below it.
    let ended = base.join("edits-4000000000-aa");
    let ended_with_files = base.join("edits-4000000001-bb");
    let running = base.join("edits-1-cc");
    let unrelated = base.join("edits-dd");
    for dir in [&ended, &ended_with_files, &running, &unrelated] {
        std::fs::create_dir_all(dir).expect("dir");
    }
    std::fs::write(ended_with_files.join("unsent.txt"), b"mine").expect("file");

    openxterm::secure_storage::sweep_stale_private_dirs(&base, "edits");

    assert!(!ended.exists());
    assert!(ended_with_files.join("unsent.txt").exists());
    assert!(running.exists(), "pid 1 is always running");
    assert!(unrelated.exists());
    let _ = std::fs::remove_dir_all(&base);
}

/// On every system: what the callers rely on.
#[test]
fn private_files_and_folders_are_made_replaced_and_removed() {
    use std::io::Write;

    let staging = PrivateTempDir::create_in(&std::env::temp_dir(), "ox test/all").unwrap();
    let root = staging.path().to_path_buf();
    let name = root.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with("ox_test_all-"), "{name}");

    // The folders on the way are made too.
    let file = root.join("settings").join("prefs.json");
    write_private_atomic(&file, b"first").unwrap();
    write_private_atomic(&file, b"second").unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"second");
    let failed = replace_private_atomic_with(&file, |new| {
        new.write_all(b"half")?;
        Err(std::io::Error::other("disk full"))
    });
    assert!(failed.is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"second");
    let left: Vec<_> = std::fs::read_dir(file.parent().unwrap()).unwrap().collect();
    assert_eq!(left.len(), 1, "no temporary file stays behind: {left:?}");

    let log = root.join("log");
    for line in [b"one\n", b"two\n"] {
        open_private_append(&log).unwrap().write_all(line).unwrap();
    }
    assert_eq!(std::fs::read(&log).unwrap(), b"one\ntwo\n");
    restrict_private_file(&log).unwrap();
    assert!(restrict_private_file(&root).is_err());
    drop(staging);
    assert!(!root.exists());
}
