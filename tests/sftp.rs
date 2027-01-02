use std::io;

use openxterm::sessions::{CredentialRef, SessionProfile};
use openxterm::sftp::{
    parse_sftp_long_listing, parse_sftp_long_listing_at, walk_remote_tree, ConflictPolicy,
    FileOperationPlan, OpenSshSftpListingProvider, RemoteEntry, RemoteEntryKind, RemotePath,
    SftpBatchRunner, SftpConnectionPlan, SftpError, MAX_DELETE_TREE_ENTRIES,
};

#[test]
fn remote_path_normalizes_segments_without_escaping_root() {
    let path = RemotePath::new("/var/log/.././www//app").expect("path should normalize");
    let clamped =
        RemotePath::new("../../etc/passwd").expect("relative escape should clamp at root");

    assert_eq!(path.as_str(), "/var/www/app");
    assert_eq!(clamped.as_str(), "/etc/passwd");
}

#[test]
fn remote_path_rejects_control_characters_that_could_escape_sftp_batch_lines() {
    for unsafe_path in [
        "/tmp/report\n2026.txt",
        "/tmp/report\r2026.txt",
        "/tmp/report\0.txt",
    ] {
        assert!(
            RemotePath::new(unsafe_path).is_err(),
            "remote path should reject control characters: {unsafe_path:?}"
        );
    }
}

#[test]
fn remote_entry_display_name_is_safe_for_user_facing_names() {
    let entry = RemoteEntry::new(
        RemotePath::new("/tmp/report-2026.txt").expect("path should normalize"),
        RemoteEntryKind::File,
    );

    assert_eq!(entry.display_name(), "report-2026.txt");
}

#[test]
fn remote_entry_models_permissions_symlink_targets_and_errors_safely() {
    let entry = RemoteEntry::new(
        RemotePath::new("/srv/current").expect("valid path"),
        RemoteEntryKind::Symlink,
    )
    .with_size(4096)
    .with_permissions(0o755)
    .with_symlink_target(RemotePath::new("/srv/releases/2026").expect("valid target"));
    let error = SftpError::permission_denied(RemotePath::new("/root").expect("valid path"));

    assert_eq!(entry.size(), 4096);
    assert_eq!(entry.permissions_octal(), Some("755".to_string()));
    assert_eq!(
        entry.symlink_target().map(RemotePath::as_str),
        Some("/srv/releases/2026")
    );
    assert_eq!(error.user_message(), "Permission denied: /root");
}

#[test]
fn destructive_and_conflicting_file_operations_require_explicit_confirmation() {
    let delete = FileOperationPlan::delete(RemotePath::new("/tmp/old.log").expect("valid path"));
    let upload = FileOperationPlan::upload(
        "/home/alice/report.txt",
        RemotePath::new("/tmp/report.txt").expect("valid path"),
        ConflictPolicy::FailIfExists,
    );
    let download = FileOperationPlan::download(
        RemotePath::new("/tmp/report.txt").expect("valid path"),
        "/home/alice/report.txt",
        ConflictPolicy::Resume,
    );
    let rename = FileOperationPlan::rename(
        RemotePath::new("/tmp/old.txt").expect("valid path"),
        RemotePath::new("/tmp/new.txt").expect("valid path"),
        ConflictPolicy::FailIfExists,
    );
    let mkdir = FileOperationPlan::mkdir(RemotePath::new("/tmp/new-dir").expect("valid path"));

    assert!(delete.requires_confirmation());
    assert!(!delete.can_start_without_prompt());
    assert!(!upload.requires_confirmation());
    assert_eq!(upload.conflict_policy(), Some(ConflictPolicy::FailIfExists));
    assert_eq!(download.conflict_policy(), Some(ConflictPolicy::Resume));
    assert_eq!(rename.conflict_policy(), Some(ConflictPolicy::FailIfExists));
    assert!(mkdir.can_start_without_prompt());
}

#[test]
fn sftp_connection_plan_builds_safe_argv_without_exposing_credentials() {
    let jump = SessionProfile::ssh("bastion", "bastion.example.com", "ops").with_port(2200);
    let profile = SessionProfile::ssh("prod", "files.internal", "deploy")
        .with_port(2222)
        .with_identity_file("/home/alice/.ssh/prod key")
        .with_keepalive_seconds(45)
        .with_jump_host(jump)
        .with_credential_ref(CredentialRef::new("keyring://openxterm/prod-password"));

    let plan = SftpConnectionPlan::from_profile(&profile).expect("profile should build sftp plan");

    assert_eq!(plan.program(), "sftp");
    assert_eq!(
        plan.argv(),
        &[
            "sftp".to_string(),
            "-P".to_string(),
            "2222".to_string(),
            "-i".to_string(),
            "/home/alice/.ssh/prod key".to_string(),
            "-o".to_string(),
            "ServerAliveInterval=45".to_string(),
            "-J".to_string(),
            "ops@bastion.example.com:2200".to_string(),
            "--".to_string(),
            "deploy@files.internal".to_string(),
        ]
    );
    assert!(!plan.argv().iter().any(|arg| arg.contains("keyring://")));
    assert_eq!(plan.args(), &plan.argv()[1..]);
    assert_eq!(
        plan.list_batch(RemotePath::new("/srv/www").unwrap()),
        "ls -la /srv/www\n"
    );
}

#[test]
fn sftp_connection_plan_quotes_list_paths_for_openssh_batch_mode() {
    let profile = SessionProfile::ssh("prod", "files.internal", "deploy");
    let plan = SftpConnectionPlan::from_profile(&profile).expect("profile should build sftp plan");

    assert_eq!(
        plan.list_batch(RemotePath::new("/srv/www/Release Notes").unwrap()),
        "ls -la \"/srv/www/Release Notes\"\n"
    );
}

#[test]
fn sftp_connection_plan_batch_args_use_openssh_batch_mode_without_changing_display_argv() {
    let profile = SessionProfile::ssh("prod", "files.internal", "deploy")
        .with_identity_file("/home/alice/.ssh/prod key");

    let plan = SftpConnectionPlan::from_profile(&profile).expect("profile should build sftp plan");

    assert_eq!(
        plan.batch_args(),
        &[
            "-P".to_string(),
            "22".to_string(),
            "-i".to_string(),
            "/home/alice/.ssh/prod key".to_string(),
            "-o".to_string(),
            "ServerAliveInterval=15".to_string(),
            "-b".to_string(),
            "-".to_string(),
            "--".to_string(),
            "deploy@files.internal".to_string(),
        ]
    );
    assert_eq!(
        plan.args().last().map(String::as_str),
        Some("deploy@files.internal")
    );
}

#[test]
fn file_operation_plans_reject_local_paths_that_could_inject_sftp_batch_lines() {
    let upload = FileOperationPlan::upload(
        "/home/alice/report.txt\nrm /srv/www/live.db",
        RemotePath::new("/srv/www/report.txt").expect("remote path"),
        ConflictPolicy::Overwrite,
    );
    let download = FileOperationPlan::download(
        RemotePath::new("/srv/www/report.txt").expect("remote path"),
        "/home/alice/report.txt\rput /etc/passwd",
        ConflictPolicy::Overwrite,
    );

    assert!(upload.to_sftp_batch_command().is_err());
    assert!(download.to_sftp_batch_command().is_err());
}

#[test]
fn file_operation_plans_render_safe_openssh_sftp_batch_commands() {
    let upload = FileOperationPlan::upload(
        "/home/alice/Release Notes.txt",
        RemotePath::new("/srv/www/Release Notes.txt").expect("remote path"),
        ConflictPolicy::Overwrite,
    );
    let download = FileOperationPlan::download(
        RemotePath::new("/srv/www/archive.zip").expect("remote path"),
        "/home/alice/archive.zip",
        ConflictPolicy::Resume,
    );
    let delete =
        FileOperationPlan::delete(RemotePath::new("/srv/www/old.log").expect("remote path"));
    let rename = FileOperationPlan::rename(
        RemotePath::new("/srv/www/current").expect("from path"),
        RemotePath::new("/srv/www/current previous").expect("to path"),
        ConflictPolicy::Overwrite,
    );
    let mkdir = FileOperationPlan::mkdir(RemotePath::new("/srv/www/new dir").expect("remote path"));
    let unsafe_upload = FileOperationPlan::upload(
        "/home/alice/report.txt",
        RemotePath::new("/srv/www/report.txt").expect("remote path"),
        ConflictPolicy::FailIfExists,
    );

    assert_eq!(
        upload
            .to_sftp_batch_command()
            .expect("overwrite upload command"),
        "put \"/home/alice/Release Notes.txt\" \"/srv/www/Release Notes.txt\"\n"
    );
    assert_eq!(
        download
            .to_sftp_batch_command()
            .expect("resume download command"),
        "get -a /srv/www/archive.zip /home/alice/archive.zip\n"
    );
    assert_eq!(
        delete.to_sftp_batch_command().expect("delete command"),
        "rm /srv/www/old.log\n"
    );
    // sftp has separate `rm` and `rmdir` and neither substitutes for the other,
    // so a directory delete has to have been built as one.
    let rmdir =
        FileOperationPlan::delete_directory(RemotePath::new("/srv/www/old dir").expect("path"));
    assert_eq!(
        rmdir.to_sftp_batch_command().expect("rmdir command"),
        "rmdir \"/srv/www/old dir\"\n"
    );
    assert!(rmdir.requires_confirmation());
    assert!(rmdir.describe().contains("directory"));
    assert_eq!(
        rename.to_sftp_batch_command().expect("rename command"),
        "rename /srv/www/current \"/srv/www/current previous\"\n"
    );
    assert_eq!(
        mkdir.to_sftp_batch_command().expect("mkdir command"),
        "mkdir \"/srv/www/new dir\"\n"
    );
    assert!(unsafe_upload.to_sftp_batch_command().is_err());
}

#[derive(Default)]
struct RecordingOperationRunner {
    expected_batch: String,
}

impl SftpBatchRunner for RecordingOperationRunner {
    fn run_batch(&self, plan: &SftpConnectionPlan, batch: &str) -> io::Result<String> {
        assert_eq!(plan.program(), "sftp");
        assert_eq!(batch, self.expected_batch);
        Ok(String::new())
    }
}

#[test]
fn openssh_sftp_provider_executes_file_operation_batches() {
    let profile = SessionProfile::ssh("prod", "files.internal", "deploy");
    let plan = SftpConnectionPlan::from_profile(&profile).expect("sftp plan");
    let provider = OpenSshSftpListingProvider::with_runner(
        plan,
        RecordingOperationRunner {
            expected_batch: "mkdir /srv/www/releases\n".to_string(),
        },
    );

    provider
        .execute_operation(&FileOperationPlan::mkdir(
            RemotePath::new("/srv/www/releases").expect("remote path"),
        ))
        .expect("operation should execute through batch runner");
}

#[derive(Default)]
struct RecordingPwdRunner;

impl SftpBatchRunner for RecordingPwdRunner {
    fn run_batch(&self, plan: &SftpConnectionPlan, batch: &str) -> io::Result<String> {
        assert_eq!(plan.program(), "sftp");
        assert_eq!(batch, "pwd\n");
        Ok("Remote working directory: /home/deploy\n".to_string())
    }
}

#[test]
fn openssh_sftp_provider_resolves_remote_home_directory_for_browser_start() {
    let profile = SessionProfile::ssh("prod", "files.internal", "deploy");
    let plan = SftpConnectionPlan::from_profile(&profile).expect("sftp plan");
    let provider = OpenSshSftpListingProvider::with_runner(plan, RecordingPwdRunner);

    let home = provider
        .resolve_home_dir()
        .expect("remote pwd output should resolve home");

    assert_eq!(home.as_str(), "/home/deploy");
}

#[test]
fn parses_openssh_sftp_long_listing_into_remote_entries() {
    let listing = "drwxr-xr-x    3 deploy   deploy       4096 Jul  7 20:11 releases\n\
-rw-r-----    1 deploy   deploy       8192 Jul  8 09:30 app.log\n\
lrwxrwxrwx    1 deploy   deploy         17 Jul  8 09:31 current -> releases/2026\n";

    let entries = parse_sftp_long_listing(RemotePath::new("/srv/www").unwrap(), listing)
        .expect("listing should parse");

    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].path.as_str(), "/srv/www/releases");
    assert_eq!(entries[0].kind, RemoteEntryKind::Directory);
    assert_eq!(entries[0].permissions_octal(), Some("755".to_string()));
    assert_eq!(entries[1].path.as_str(), "/srv/www/app.log");
    assert_eq!(entries[1].kind, RemoteEntryKind::File);
    assert_eq!(entries[1].size(), 8192);
    assert_eq!(entries[2].path.as_str(), "/srv/www/current");
    assert_eq!(entries[2].kind, RemoteEntryKind::Symlink);
    assert_eq!(
        entries[2].symlink_target().map(RemotePath::as_str),
        Some("/srv/www/releases/2026")
    );
}

#[test]
fn listing_skips_dot_and_dot_dot_entries() {
    let listing = "drwxr-xr-x    3 deploy   deploy       4096 Jul  7 20:11 .\n\
drwxr-xr-x    9 root     root         4096 Jul  1 08:00 ..\n\
drwxr-xr-x    3 deploy   deploy       4096 Jul  7 20:11 releases\n";

    let entries = parse_sftp_long_listing(RemotePath::new("/srv/www").unwrap(), listing)
        .expect("listing should parse");

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path.as_str(), "/srv/www/releases");
}

#[test]
fn listing_reads_the_qualified_names_a_real_ls_la_returns() {
    // The shape production actually parses, captured from OpenSSH 9.6 against
    // a real host. `SftpConnectionPlan::list_batch` always passes a path, and
    // given an argument sftp qualifies every name it prints - so the bare form
    // every other test here feeds is the one form the application never sees.
    //
    // Two bugs lived behind that gap. The `.`/`..` filter compared against
    // bare names, so every remote directory listed two extra rows named after
    // its own parent; and `remote_child` concatenated the qualified name onto
    // the directory, so each entry's path came out with the prefix doubled.
    let listing = "sftp> ls -la /root\ndrwx------    ? root     root         4096 Sep  8 14:00 /root/.\ndrwxr-xr-x    ? root     root         4096 Sep  8 13:43 /root/..\ndrwx------    ? root     root         4096 Sep  6 17:12 /root/.aws\n-rw-r--r--    ? root     root         3403 Mar 31 13:31 /root/.bashrc\nlrwxrwxrwx    ? root     root           17 Jul  8 09:31 /root/current -> releases/2026\n";

    let entries = parse_sftp_long_listing(RemotePath::new("/root").unwrap(), listing)
        .expect("a real listing should parse");

    // Three real entries; `.` and `..` are gone rather than rendered as two
    // rows both named "root".
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].path.as_str(), "/root/.aws");
    assert_eq!(entries[0].display_name(), ".aws");
    assert_eq!(entries[0].kind, RemoteEntryKind::Directory);
    // Not "/root/root/.bashrc": the prefix is applied once.
    assert_eq!(entries[1].path.as_str(), "/root/.bashrc");
    assert_eq!(entries[1].display_name(), ".bashrc");
    assert_eq!(entries[1].size(), 3403);
    // A qualified name on the left of `->` still reduces, and the relative
    // target is still resolved against the directory rather than the name.
    assert_eq!(entries[2].path.as_str(), "/root/current");
    assert_eq!(entries[2].display_name(), "current");
    assert_eq!(
        entries[2].symlink_target().map(RemotePath::as_str),
        Some("/root/releases/2026")
    );

    // A listing of the root directory qualifies to a single leading slash, and
    // must not lose its entries to the separator special case.
    let root_listing = "drwxr-xr-x    ? root     root         4096 Sep  8 14:00 /.\ndrwxr-xr-x    ? root     root         4096 Sep  8 14:00 /..\ndrwxr-xr-x    ? root     root         4096 Sep  8 14:00 /etc\n";
    let entries = parse_sftp_long_listing(RemotePath::new("/").unwrap(), root_listing)
        .expect("a root listing should parse");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path.as_str(), "/etc");
}

#[test]
fn parses_openssh_sftp_batch_output_without_prompt_and_total_noise() {
    let listing = "sftp> ls -la /srv/www\n\
total 12\n\
drwxr-xr-x    3 deploy   deploy       4096 Jul  7 20:11 releases\n\
-rw-r-----    1 deploy   deploy       8192 Jul  8 09:30 app.log\n";

    let entries = parse_sftp_long_listing(RemotePath::new("/srv/www").unwrap(), listing)
        .expect("batch listing should ignore sftp prompt and total lines");

    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path.as_str(), "/srv/www/releases");
    assert_eq!(entries[1].path.as_str(), "/srv/www/app.log");
}

#[test]
fn recursive_transfers_add_the_r_flag_to_batch_commands() {
    let upload = FileOperationPlan::upload(
        "/home/a/dir",
        RemotePath::new("/srv/dir").unwrap(),
        ConflictPolicy::Overwrite,
    )
    .with_recursive();
    assert_eq!(
        upload.to_sftp_batch_command().unwrap(),
        "put -r /home/a/dir /srv/dir\n"
    );

    let download = FileOperationPlan::download(
        RemotePath::new("/srv/dir").unwrap(),
        "/home/a/dir",
        ConflictPolicy::Resume,
    )
    .with_recursive();
    assert_eq!(
        download.to_sftp_batch_command().unwrap(),
        "get -a -r /srv/dir /home/a/dir\n"
    );

    // Non-recursive commands are unchanged.
    let plain = FileOperationPlan::upload(
        "/home/a/f.txt",
        RemotePath::new("/srv/f.txt").unwrap(),
        ConflictPolicy::Overwrite,
    );
    assert_eq!(
        plain.to_sftp_batch_command().unwrap(),
        "put /home/a/f.txt /srv/f.txt\n"
    );
}

#[test]
fn sftp_plan_emits_compression_but_never_agent_forwarding() {
    use openxterm::sessions::SessionProfile;
    use openxterm::sftp::SftpConnectionPlan;

    let mut profile = SessionProfile::ssh("opts", "host.example.com", "alice");
    profile.agent_forwarding = true;
    profile.compression = true;
    let plan = SftpConnectionPlan::from_profile(&profile).expect("valid profile");
    assert!(plan.argv().contains(&"-C".to_string()));
    // Agent forwarding is a shell-session concern, not a transfer one.
    assert!(!plan.argv().contains(&"-A".to_string()));
}

/// A fake remote tree: directory path -> its entries.
fn fake_lister<'a>(
    tree: &'a [(&'static str, Vec<(&'static str, RemoteEntryKind)>)],
) -> impl FnMut(&RemotePath) -> io::Result<Vec<RemoteEntry>> + 'a {
    move |path: &RemotePath| {
        let entries = tree
            .iter()
            .find(|(dir, _)| *dir == path.as_str())
            .map(|(_, entries)| entries.clone())
            .ok_or_else(|| io::Error::other(format!("no such directory {}", path.as_str())))?;
        Ok(entries
            .into_iter()
            .map(|(name, kind)| RemoteEntry::new(RemotePath::new(name).expect("valid path"), kind))
            .collect())
    }
}

#[test]
fn walking_a_tree_lists_children_before_their_parents() {
    let tree = [
        (
            "/srv/app",
            vec![
                ("/srv/app/README", RemoteEntryKind::File),
                ("/srv/app/logs", RemoteEntryKind::Directory),
            ],
        ),
        (
            "/srv/app/logs",
            vec![
                ("/srv/app/logs/old", RemoteEntryKind::Directory),
                ("/srv/app/logs/today.log", RemoteEntryKind::File),
            ],
        ),
        (
            "/srv/app/logs/old",
            vec![("/srv/app/logs/old/1.log", RemoteEntryKind::File)],
        ),
    ];
    let root = RemotePath::new("/srv/app").expect("root");
    let walked = walk_remote_tree(&root, fake_lister(&tree), &|| false)
        .expect("walk succeeds")
        .expect("not cancelled");

    // Every file, in listing order.
    let files: Vec<&str> = walked.files.iter().map(RemotePath::as_str).collect();
    assert_eq!(
        files,
        [
            "/srv/app/README",
            "/srv/app/logs/old/1.log",
            "/srv/app/logs/today.log",
        ]
    );
    // Directories deepest-first, with the root last - `rmdir` only removes an
    // empty directory, so any other order fails partway through.
    let dirs: Vec<&str> = walked.directories.iter().map(RemotePath::as_str).collect();
    assert_eq!(dirs, ["/srv/app/logs/old", "/srv/app/logs", "/srv/app"]);
    assert_eq!(walked.len(), 6);
}

#[test]
fn walking_a_tree_never_follows_a_symlink() {
    // The safety property this whole walk hangs on. A link to `/` inside the
    // tree must be unlinked, not descended into - otherwise "delete this
    // folder" would enumerate the entire remote filesystem.
    let tree = [(
        "/srv/app",
        vec![
            ("/srv/app/escape", RemoteEntryKind::Symlink),
            ("/srv/app/real.txt", RemoteEntryKind::File),
        ],
    )];
    let root = RemotePath::new("/srv/app").expect("root");
    // The lister has no entry for the link target, so descending into it would
    // error rather than silently succeed.
    let walked = walk_remote_tree(&root, fake_lister(&tree), &|| false)
        .expect("walk succeeds")
        .expect("not cancelled");

    let files: Vec<&str> = walked.files.iter().map(RemotePath::as_str).collect();
    assert_eq!(files, ["/srv/app/escape", "/srv/app/real.txt"]);
    let dirs: Vec<&str> = walked.directories.iter().map(RemotePath::as_str).collect();
    assert_eq!(dirs, ["/srv/app"]);
}

#[test]
fn walking_an_oversized_tree_refuses_rather_than_truncating() {
    // Truncating would half-delete the tree and then fail at the final rmdir,
    // leaving the remote host in a state nobody asked for. Refusing is the only
    // outcome the user can reason about.
    let huge: Vec<(&str, RemoteEntryKind)> = (0..MAX_DELETE_TREE_ENTRIES + 10)
        .map(|index| {
            let leaked: &'static str = Box::leak(format!("/srv/app/{index}").into_boxed_str());
            (leaked, RemoteEntryKind::File)
        })
        .collect();
    let tree = [("/srv/app", huge)];
    let root = RemotePath::new("/srv/app").expect("root");
    let error = walk_remote_tree(&root, fake_lister(&tree), &|| false)
        .expect_err("an oversized tree is refused");
    assert!(error.contains("delete it in pieces"), "{error}");
}

#[test]
fn walking_a_tree_stops_when_cancelled() {
    let tree = [(
        "/srv/app",
        vec![("/srv/app/one.txt", RemoteEntryKind::File)],
    )];
    let root = RemotePath::new("/srv/app").expect("root");
    let walked = walk_remote_tree(&root, fake_lister(&tree), &|| true).expect("walk succeeds");
    assert_eq!(walked, None, "a cancelled walk yields no plan at all");
}

#[test]
fn a_delete_tree_batch_removes_files_then_directories() {
    let plan = FileOperationPlan::DeleteTree {
        root: RemotePath::new("/srv/app").expect("root"),
        files: vec![
            RemotePath::new("/srv/app/README").expect("file"),
            RemotePath::new("/srv/app/logs/one .log").expect("file"),
        ],
        directories: vec![
            RemotePath::new("/srv/app/logs").expect("dir"),
            RemotePath::new("/srv/app").expect("dir"),
        ],
    };

    assert_eq!(
        plan.to_sftp_batch_command().expect("batch"),
        "rm /srv/app/README\n\
         rm \"/srv/app/logs/one .log\"\n\
         rmdir /srv/app/logs\n\
         rmdir /srv/app\n"
    );
    // Irreversible, so it goes through the same confirmation gate as a plain
    // delete, and it says how much is going.
    assert!(plan.requires_confirmation());
    assert_eq!(plan.delete_tree_len(), 4);
    assert!(plan.describe().contains("4 entries"));
    assert_eq!(plan.conflict_policy(), None);

    // A plan that does not end at the directory it claims to remove is
    // malformed; emitting a partial teardown would be worse than refusing.
    let malformed = FileOperationPlan::DeleteTree {
        root: RemotePath::new("/srv/app").expect("root"),
        files: Vec::new(),
        directories: vec![RemotePath::new("/srv/app/logs").expect("dir")],
    };
    assert!(malformed.to_sftp_batch_command().is_err());
}

/// A rename must not silently clobber. sftp's plain `rename` is
/// SSH2_FXP_RENAME, which the server fails when the destination exists, so
/// fail-if-exists is expressible after all — it was previously rejected as
/// unenforceable and failed at the worker instead of renaming.
#[test]
fn rename_conflict_policies_map_onto_the_sftp_commands_that_enforce_them() {
    let plan = |policy| {
        FileOperationPlan::rename(
            RemotePath::new("/srv/app/old.conf").expect("from path"),
            RemotePath::new("/srv/app/new.conf").expect("to path"),
            policy,
        )
    };

    assert_eq!(
        plan(ConflictPolicy::FailIfExists)
            .to_sftp_batch_command()
            .expect("fail-if-exists rename is expressible"),
        // -l forces the legacy rename, which the server fails when the
        // destination exists. Plain `rename` uses posix-rename and clobbers.
        "rename -l /srv/app/old.conf /srv/app/new.conf\n"
    );
    assert_eq!(
        plan(ConflictPolicy::Overwrite)
            .to_sftp_batch_command()
            .expect("overwrite rename is expressible"),
        "rename /srv/app/old.conf /srv/app/new.conf\n"
    );

    // Resume has no meaning for a directory-entry move, so it stays an error
    // rather than quietly becoming one of the other two.
    let resume = plan(ConflictPolicy::Resume).to_sftp_batch_command();
    assert!(resume.is_err(), "a rename cannot resume");
    assert!(
        resume.unwrap_err().contains("cannot resume"),
        "the error should say why"
    );
}

/// The rename prompt asks for fail-if-exists, so that policy has to survive
/// all the way to a command. This is the regression the prompt path hit: the
/// draft built cleanly and only failed once the worker ran the batch.
#[test]
fn rename_prompt_policy_reaches_a_runnable_command() {
    let prompt = openxterm::native_window::entry_prompt(
        "app-server",
        openxterm::native_window::SftpPromptAction::Rename,
        std::path::Path::new("/srv/app/old.conf"),
        false,
    );
    let draft = openxterm::native_window::sftp_prompt_operation(&prompt)
        .expect("the rename prompt builds a draft");
    assert_eq!(draft.conflict_policy, ConflictPolicy::FailIfExists);

    let plan = FileOperationPlan::rename(
        RemotePath::new("/srv/app/old.conf").expect("from path"),
        RemotePath::new("/srv/app/renamed.conf").expect("to path"),
        draft.conflict_policy,
    );
    assert!(
        plan.to_sftp_batch_command().is_ok(),
        "the policy the prompt sets must be runnable"
    );
}

/// A password-authenticated session could open a shell but not list a remote
/// directory or run a transfer: from_profile only ever looked at
/// AuthMethod::IdentityFile, and the askpass environment was attached to
/// terminal tabs only.
#[test]
fn password_sessions_carry_the_askpass_environment_and_ask_for_interactive_auth() {
    let profile = SessionProfile::ssh("app-server", "app.example.com", "deploy")
        .with_password_auth()
        .with_credential_ref(CredentialRef::new("openxterm/app-server"));
    let plan = SftpConnectionPlan::from_profile(&profile).expect("plan builds");

    let env: Vec<&str> = plan.env().iter().map(|(key, _)| key.as_str()).collect();
    assert!(
        env.contains(&"SSH_ASKPASS") && env.contains(&"OPENXTERM_ASKPASS_REF"),
        "the askpass handshake must reach the sftp spawn, got {env:?}"
    );
    assert!(
        plan.env()
            .iter()
            .any(|(key, value)| key == "SSH_ASKPASS_REQUIRE" && value == "force"),
        "forcing askpass is what keeps the password off the pty"
    );

    // Batch mode implies BatchMode=yes on the ssh child, which disables
    // password auth. The request to keep it interactive has to precede -b,
    // because OpenSSH takes the first value of an option.
    let batch = plan.batch_args();
    let batch_mode = batch
        .iter()
        .position(|arg| arg == "BatchMode=no")
        .expect("a password session must ask for interactive auth");
    let dash_b = batch
        .iter()
        .position(|arg| arg == "-b")
        .expect("batch mode is still how commands are fed in");
    assert!(
        batch_mode < dash_b,
        "BatchMode=no must come before -b, got {batch:?}"
    );
}

/// A key-based session must be byte-for-byte what it was, since that is the
/// path that already worked.
#[test]
fn key_and_agent_sessions_are_unchanged_by_the_password_handling() {
    let key = SessionProfile::ssh("build", "build.example.com", "ci")
        .with_identity_file("/home/ci/.ssh/id_ed25519");
    let key_plan = SftpConnectionPlan::from_profile(&key).expect("plan builds");
    assert!(
        key_plan.env().is_empty(),
        "a key session needs no askpass environment"
    );
    assert!(
        !key_plan.argv().iter().any(|arg| arg == "BatchMode=no"),
        "a key session keeps the argv it had, got {:?}",
        key_plan.argv()
    );
    assert!(key_plan.argv().iter().any(|arg| arg == "-i"));

    // Agent authentication needs nothing added: SSH_AUTH_SOCK is inherited,
    // because no spawn site clears the environment.
    let agent = SessionProfile::ssh("gateway", "gw.example.com", "ops");
    let agent_plan = SftpConnectionPlan::from_profile(&agent).expect("plan builds");
    assert!(agent_plan.env().is_empty());
    assert!(!agent_plan.argv().iter().any(|arg| arg == "BatchMode=no"));
}

/// Reconstruct an instant the way the parser does, for readable expectations.
fn utc(year: i64, month: u32, day: u32, hour: u32, minute: u32) -> std::time::SystemTime {
    fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
        let year = year - i64::from(month <= 2);
        let era = if year >= 0 { year } else { year - 399 } / 400;
        let year_of_era = year - era * 400;
        let month = i64::from(month);
        let day_of_year =
            (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }
    let secs = days_from_civil(year, month, day) * 86_400
        + i64::from(hour) * 3600
        + i64::from(minute) * 60;
    std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64)
}

#[test]
fn a_listing_carries_the_modification_time_in_both_of_ls_two_forms() {
    // The Modified column was an em dash on every remote row: the three date
    // columns were parsed only as positions and thrown away. `ls -la` prints
    // `Sep  1 09:14` for something recent and `Sep  1  2024` for anything
    // older, and both have to land.
    let now = utc(2026, 9, 1, 12, 0);
    let listing = "\
drwxr-xr-x    2 www  www   4096 Sep  1 09:14 recent_dir
-rw-r--r--    1 www  www    120 Mar 14 2024 old_file
-rw-r--r--    1 www  www     10 Jan  2 00:00 midnight
";
    let entries = parse_sftp_long_listing_at(RemotePath::new("/srv/www").unwrap(), listing, now)
        .expect("the listing parses");

    let by_name = |name: &str| {
        entries
            .iter()
            .find(|entry| entry.display_name() == name)
            .unwrap_or_else(|| panic!("{name} missing"))
    };
    assert_eq!(
        by_name("recent_dir").modified(),
        Some(utc(2026, 9, 1, 9, 14))
    );
    assert_eq!(by_name("old_file").modified(), Some(utc(2024, 3, 14, 0, 0)));
    assert_eq!(by_name("midnight").modified(), Some(utc(2026, 1, 2, 0, 0)));
}

#[test]
fn a_december_listing_read_in_january_is_dated_to_last_year() {
    // The recent form carries no year. Assuming the current one would date a
    // file from three weeks ago six weeks into the future — a bug that only
    // ever shows up in January, which is exactly why the clock is injected.
    let new_year = utc(2027, 1, 5, 10, 0);
    let listing = "-rw-r--r--    1 www  www   4096 Dec 20 23:30 log\n";
    let entries = parse_sftp_long_listing_at(RemotePath::new("/srv").unwrap(), listing, new_year)
        .expect("the listing parses");
    assert_eq!(entries[0].modified(), Some(utc(2026, 12, 20, 23, 30)));

    // A date that is only slightly ahead is this year's: clock skew between
    // the two machines must not push today's file back a year.
    let listing = "-rw-r--r--    1 www  www   4096 Jan  5 10:05 fresh\n";
    let entries = parse_sftp_long_listing_at(RemotePath::new("/srv").unwrap(), listing, new_year)
        .expect("the listing parses");
    assert_eq!(entries[0].modified(), Some(utc(2027, 1, 5, 10, 5)));
}

#[test]
fn an_unreadable_date_still_lists_the_file() {
    // A locale this parser does not know must cost the date column, not the
    // whole directory.
    let listing = "-rw-r--r--    1 www  www    120 mai 14 2024 rapport.txt\n";
    let entries = parse_sftp_long_listing_at(
        RemotePath::new("/srv").unwrap(),
        listing,
        utc(2026, 9, 1, 12, 0),
    )
    .expect("an unknown month must not fail the listing");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].display_name(), "rapport.txt");
    assert_eq!(entries[0].size(), 120);
    assert_eq!(entries[0].modified(), None);
}

#[test]
fn sftp_batch_args_end_options_before_the_destination() {
    let profile = SessionProfile::ssh("prod", "files.internal", "deploy");
    let plan = SftpConnectionPlan::from_profile(&profile).unwrap();

    let args = plan.batch_args();
    assert_eq!(
        &args[args.len() - 4..],
        ["-b", "-", "--", "deploy@files.internal"]
    );
}

#[test]
fn fdinfo_position_reads_the_offset() {
    use openxterm::sftp::fdinfo_position;

    assert_eq!(
        fdinfo_position("pos:\t4096\nflags:\t0100000\nmnt_id:\t31\nino:\t12\n"),
        Some(4096)
    );
    assert_eq!(fdinfo_position("flags:\t0100000\n"), None);
}

/// Read against this very process: an open file's offset is what an upload's
/// progress is sampled from.
#[cfg(target_os = "linux")]
#[test]
fn read_position_follows_an_open_file() {
    use std::io::{Read, Write};

    let dir = std::env::temp_dir().join(format!("openxterm-read-position-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("upload.bin");
    std::fs::File::create(&path)
        .unwrap()
        .write_all(&[7u8; 10_000])
        .unwrap();
    let path = std::fs::canonicalize(&path).unwrap();

    let mut file = std::fs::File::open(&path).unwrap();
    let mut buffer = [0u8; 3_000];
    file.read_exact(&mut buffer).unwrap();
    assert_eq!(
        openxterm::sftp::read_position(std::process::id(), &path),
        Some(3_000)
    );
    drop(file);
    assert_eq!(
        openxterm::sftp::read_position(std::process::id(), &path),
        None
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn tree_size_adds_up_the_files_under_a_folder() {
    use openxterm::sftp::{open_file_under, tree_size};
    use std::io::Read;

    let root = std::env::temp_dir().join(format!("openxterm-tree-size-{}", std::process::id()));
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("a"), vec![0u8; 100]).unwrap();
    std::fs::write(root.join("sub/b"), vec![0u8; 23]).unwrap();
    // A link back up would loop forever if it were followed.
    std::os::unix::fs::symlink(&root, root.join("sub/loop")).unwrap();
    assert_eq!(tree_size(&root), 123);

    // The file being read under the folder is found, with its offset.
    let root = std::fs::canonicalize(&root).unwrap();
    let mut file = std::fs::File::open(root.join("sub/b")).unwrap();
    file.read_exact(&mut [0u8; 5]).unwrap();
    assert_eq!(
        open_file_under(std::process::id(), &root),
        Some((root.join("sub/b"), 5))
    );
    drop(file);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn listing_times_are_read_in_this_machines_zone() {
    use openxterm::sftp::parse_sftp_long_listing_in;

    // sftp formats `ls -l` with localtime() on the client. A file saved at
    // 02:37 local time in US Central (UTC-5) was shown as "5h ago" when the
    // column was read as UTC.
    let central = |wall_clock: i64| wall_clock + 5 * 3600;
    let now = utc(2026, 10, 28, 7, 38);
    let listing = "-rw-rw-r--    1 u    u          9 Oct 28 02:37 app.yaml\n";
    let entries =
        parse_sftp_long_listing_in(RemotePath::new("/srv").unwrap(), listing, now, &central)
            .expect("the listing parses");
    assert_eq!(entries[0].modified(), Some(utc(2026, 10, 28, 7, 37)));

    // The year inference works on the real instant too: 23:30 local on Dec 31
    // is already January 1 in UTC, and is still this year's file.
    let new_year = utc(2027, 1, 1, 5, 0);
    let listing = "-rw-r--r--    1 u    u          1 Dec 31 23:30 late\n";
    let entries = parse_sftp_long_listing_in(
        RemotePath::new("/srv").unwrap(),
        listing,
        new_year,
        &central,
    )
    .expect("the listing parses");
    assert_eq!(entries[0].modified(), Some(utc(2027, 1, 1, 4, 30)));
}

#[test]
fn the_local_zone_conversion_round_trips_with_localtime() {
    use openxterm::sftp::local_wall_clock_to_utc;

    // Whatever zone the test runs in: an instant's local wall clock maps
    // back to the same instant.
    let instant = 1_793_000_000;
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(instant as u64);
    let clock = openxterm::local_time::at(at);
    let wall_clock = instant + i64::from(clock.utc_offset_minutes) * 60;
    assert_eq!(local_wall_clock_to_utc(wall_clock), instant);
}

/// Opening a link to a folder lists the folder: its children under `link/`.
#[test]
fn listing_a_link_to_a_folder_lists_its_children() {
    let listing = "\
drwxrwxr-x    ? ops      ops          4096 Oct 28 08:34 /srv/ld/.
drwxrwxr-x    ? ops      ops          4096 Oct 28 08:34 /srv/ld/..
-rw-rw-r--    ? ops      ops             0 Oct 28 08:34 /srv/ld/inner
";
    let entries = parse_sftp_long_listing(RemotePath::new("/srv/ld").unwrap(), listing).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path.as_str(), "/srv/ld/inner");
}

/// Opening a link to a file, or a broken link, prints that one line under its
/// own name. That is not a folder, and must not be shown as one holding a file
/// named after itself.
#[test]
fn listing_a_file_is_not_a_folder() {
    for line in [
        "-rw-rw-r--    ? ops      ops             0 Oct 28 08:34 /srv/lf\n",
        "lrwxrwxrwx    ? ops      ops             7 Oct 28 08:34 /srv/broken\n",
    ] {
        let path = line.split_whitespace().last().unwrap();
        let error = parse_sftp_long_listing(RemotePath::new(path).unwrap(), line).unwrap_err();
        assert_eq!(error, "not a folder");
    }
}

#[test]
fn a_file_copy_is_one_server_side_cp() {
    let plan = FileOperationPlan::copy(
        RemotePath::new("/srv/a b.txt").unwrap(),
        RemotePath::new("/srv/a b copy.txt").unwrap(),
    );
    assert_eq!(
        plan.to_sftp_batch_command().unwrap(),
        "cp \"/srv/a b.txt\" \"/srv/a b copy.txt\"\n"
    );
    assert!(!plan.requires_confirmation());
}

#[test]
fn a_folder_copy_makes_folders_parent_first_then_copies_files() {
    use openxterm::sftp::{copy_tree_plan, RemoteTree};
    let path = |p: &str| RemotePath::new(p).unwrap();
    // As the walk returns it: children before parents.
    let tree = RemoteTree {
        files: vec![path("/srv/site/index.html"), path("/srv/site/css/a.css")],
        directories: vec![path("/srv/site/css"), path("/srv/site")],
    };
    let plan = copy_tree_plan(path("/srv/site"), path("/srv/site copy"), tree).unwrap();
    assert_eq!(
        plan.to_sftp_batch_command().unwrap(),
        "mkdir \"/srv/site copy\"\n\
         mkdir \"/srv/site copy/css\"\n\
         cp /srv/site/index.html \"/srv/site copy/index.html\"\n\
         cp /srv/site/css/a.css \"/srv/site copy/css/a.css\"\n"
    );
}

#[test]
fn a_folder_copy_into_itself_is_refused() {
    use openxterm::sftp::{copy_tree_plan, RemoteTree};
    let path = |p: &str| RemotePath::new(p).unwrap();
    let tree = RemoteTree {
        files: Vec::new(),
        directories: vec![path("/srv/site")],
    };
    assert!(copy_tree_plan(path("/srv/site"), path("/srv/site/inner"), tree.clone()).is_err());
    assert!(copy_tree_plan(path("/srv/site"), path("/srv/site2"), tree).is_ok());
}

/// The name is the rest of the line, verbatim: re-joining split columns made
/// `two  spaces.txt` into `two spaces.txt`, a file that does not exist.
#[test]
fn listing_keeps_names_with_repeated_leading_and_trailing_spaces() {
    let listing = "\
drwxr-xr-x    3 ops      ops          4096 Oct 28 08:34 /srv/x/.
-rw-r--r--    1 ops      ops            12 Oct 28 08:34 /srv/x/two  spaces.txt
-rw-r--r--    1 ops      ops            12 Oct 28 08:34 /srv/x/ leading
-rw-r--r--    1 ops      ops            12 Oct 28 08:34 /srv/x/trailing 
lrwxrwxrwx    1 ops      ops             9 Oct 28 08:34 /srv/x/a  link -> two  spaces.txt
";
    let entries = parse_sftp_long_listing(RemotePath::new("/srv/x").unwrap(), listing).unwrap();
    let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/srv/x/two  spaces.txt",
            "/srv/x/ leading",
            "/srv/x/trailing ",
            "/srv/x/a  link",
        ]
    );
    assert_eq!(
        entries[3].symlink_target().map(|target| target.as_str()),
        Some("/srv/x/two  spaces.txt")
    );
}

/// One line the parser cannot read no longer hides the rest of the folder.
#[test]
fn listing_skips_a_line_it_cannot_read() {
    let listing = "\
-rw-r--r--    1 ops      ops            12 Oct 28 08:34 /srv/x/ok.txt
garbage line
-rw-r--r--    1 ops      ops          lots Oct 28 08:34 /srv/x/bad-size
?????????     1 ops      ops            12 Oct 28 08:34 /srv/x/bad-mode
-rw-r--r--    1 ops      ops            12 Oct 28 08:34 /srv/x/also-ok.txt
";
    let entries = parse_sftp_long_listing(RemotePath::new("/srv/x").unwrap(), listing).unwrap();
    let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
    assert_eq!(paths, ["/srv/x/ok.txt", "/srv/x/also-ok.txt"]);
}

/// Output with nothing readable in it is still an error, not an empty folder:
/// an empty folder lists `.` and `..`.
#[test]
fn listing_with_nothing_readable_is_an_error() {
    let error =
        parse_sftp_long_listing(RemotePath::new("/srv/x").unwrap(), "garbage line\n").unwrap_err();
    assert!(error.contains("garbage line"), "{error}");
    let empty = "\
drwxr-xr-x    2 ops      ops          4096 Oct 28 08:34 /srv/x/.
drwxr-xr-x    9 ops      ops          4096 Oct 28 08:34 /srv/x/..
";
    let entries = parse_sftp_long_listing(RemotePath::new("/srv/x").unwrap(), empty).unwrap();
    assert!(entries.is_empty());
}
