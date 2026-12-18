use std::path::PathBuf;

use openxterm::session_store::{SessionStore, SessionStoreError};
use openxterm::sessions::SessionProfile;

fn temp_store_path(test_name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-{test_name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("sessions.json")
}

#[cfg(unix)]
#[test]
fn saved_sessions_are_private_to_the_current_user() {
    use std::os::unix::fs::PermissionsExt;

    let path = temp_store_path("private_modes");
    let mut store = SessionStore::open(&path).expect("open");
    store
        .add(SessionProfile::ssh("prod", "api.internal", "deploy"))
        .expect("save");

    let file_mode = std::fs::metadata(&path)
        .expect("session metadata")
        .permissions()
        .mode()
        & 0o777;
    let directory_mode = std::fs::metadata(path.parent().unwrap())
        .expect("config directory metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(file_mode, 0o600);
    assert_eq!(directory_mode, 0o700);
}

#[cfg(unix)]
#[test]
fn session_writer_rejects_a_symlinked_store_directory() {
    use std::os::unix::fs::symlink;

    let path = temp_store_path("symlinked_parent");
    let directory = path.parent().unwrap();
    let victim = directory.with_extension("victim");
    let _ = std::fs::remove_file(directory);
    let _ = std::fs::remove_dir_all(&victim);
    std::fs::create_dir_all(directory.parent().unwrap()).expect("test root");
    std::fs::create_dir_all(&victim).expect("victim directory");
    symlink(&victim, directory).expect("symlink store directory");

    let mut store = SessionStore::open(&path).expect("open through missing target");
    let result = store.add(SessionProfile::ssh("prod", "api.internal", "deploy"));

    assert!(matches!(result, Err(SessionStoreError::Io(_))));
    assert!(!victim.join("sessions.json").exists());
}

#[test]
fn store_loads_legacy_profiles_with_safe_defaults() {
    let path = temp_store_path("legacy_defaults");
    std::fs::create_dir_all(path.parent().unwrap()).expect("mkdir");
    std::fs::write(
        &path,
        r#"[
  {
    "name": "legacy",
    "host": "legacy.internal",
    "username": "deploy"
  }
]"#,
    )
    .expect("write legacy store");

    let store = SessionStore::open(&path).expect("legacy profile should migrate");
    let profile = store.find("legacy").expect("legacy session");
    assert_eq!(profile.port, 22);
    assert!(profile.folder.is_none());
    assert!(profile.tags.is_empty());
    assert!(!profile.favorite);
    assert!(profile.jump_host.is_none());
    assert!(profile.port_forwards.is_empty());
}

#[test]
fn store_round_trips_sessions_through_json_on_disk() {
    let path = temp_store_path("round_trip");

    let mut store = SessionStore::open(&path).expect("missing file should open empty");
    assert!(store.is_empty());

    let profile = SessionProfile::ssh("prod", "api.internal", "deploy")
        .with_port(2222)
        .with_identity_file("/home/alice/.ssh/prod_ed25519");
    store.add(profile.clone()).expect("add should persist");

    let reloaded = SessionStore::open(&path).expect("saved file should parse");
    assert_eq!(reloaded.sessions(), &[profile]);
    assert_eq!(reloaded.find("prod").map(|p| p.port), Some(2222));
}

#[test]
fn store_rejects_duplicate_names_and_invalid_profiles() {
    let path = temp_store_path("rejects");
    let mut store = SessionStore::open(&path).expect("open");

    store
        .add(SessionProfile::ssh("prod", "api.internal", "deploy"))
        .expect("first add");

    let duplicate = store.add(SessionProfile::ssh("prod", "other.internal", "deploy"));
    assert!(matches!(
        duplicate,
        Err(SessionStoreError::DuplicateName(name)) if name == "prod"
    ));

    let invalid = store.add(SessionProfile::ssh("", "", ""));
    assert!(matches!(invalid, Err(SessionStoreError::InvalidProfile)));

    assert_eq!(store.sessions().len(), 1);
}

#[test]
fn store_remove_persists_and_reports_whether_anything_changed() {
    let path = temp_store_path("remove");
    let mut store = SessionStore::open(&path).expect("open");
    store
        .add(SessionProfile::ssh("prod", "api.internal", "deploy"))
        .expect("add");

    assert!(!store.remove("missing").expect("remove missing"));
    assert!(store.remove("prod").expect("remove prod"));

    let reloaded = SessionStore::open(&path).expect("reload");
    assert!(reloaded.is_empty());
}

#[test]
fn store_refuses_to_silently_discard_a_corrupt_sessions_file() {
    let path = temp_store_path("corrupt");
    std::fs::create_dir_all(path.parent().unwrap()).expect("mkdir");
    std::fs::write(&path, "not json").expect("write corrupt file");

    assert!(matches!(
        SessionStore::open(&path),
        Err(SessionStoreError::Parse(_))
    ));
}

#[test]
fn store_update_replaces_renames_and_guards_duplicates() {
    let path = temp_store_path("update");
    let mut store = SessionStore::open(&path).expect("open");
    store
        .add(SessionProfile::ssh("prod", "api.internal", "deploy"))
        .expect("add prod");
    store
        .add(SessionProfile::ssh("staging", "stage.internal", "deploy"))
        .expect("add staging");

    // Plain field update.
    let updated = SessionProfile::ssh("prod", "api2.internal", "deploy").with_port(2200);
    store.update("prod", updated).expect("update");
    assert_eq!(store.find("prod").map(|p| p.port), Some(2200));

    // Rename keeps position and persists.
    let renamed = SessionProfile::ssh("production", "api2.internal", "deploy");
    store.update("prod", renamed).expect("rename");
    assert!(store.find("prod").is_none());
    assert_eq!(
        SessionStore::open(&path)
            .expect("reload")
            .sessions()
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        vec!["production", "staging"]
    );

    // Renaming onto an existing name is rejected.
    let conflict = SessionProfile::ssh("staging", "x.internal", "deploy");
    assert!(matches!(
        store.update("production", conflict),
        Err(SessionStoreError::DuplicateName(name)) if name == "staging"
    ));

    // Updating a missing session is an error.
    assert!(matches!(
        store.update("ghost", SessionProfile::ssh("ghost", "h", "u")),
        Err(SessionStoreError::NotFound(name)) if name == "ghost"
    ));
}

#[test]
fn export_and_import_merge_sessions_by_name() {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-store-import-export", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut source = SessionStore::open(dir.join("source.json")).expect("open source");
    source
        .add(SessionProfile::ssh("alpha", "alpha.internal", "deploy"))
        .expect("add alpha");
    source
        .add(SessionProfile::ssh("beta", "beta.internal", "deploy"))
        .expect("add beta");

    let export_path = dir.join("export.json");
    let exported = source.export_to(&export_path).expect("export");
    assert_eq!(exported, 2);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&export_path)
                .expect("export metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }

    // The destination already has 'alpha' pointing elsewhere; it survives.
    let mut destination = SessionStore::open(dir.join("dest.json")).expect("open dest");
    destination
        .add(SessionProfile::ssh("alpha", "existing.internal", "root"))
        .expect("add existing alpha");

    let (added, skipped) = destination.import_from(&export_path).expect("import");
    assert_eq!((added, skipped), (1, 1));
    assert_eq!(
        destination.find("alpha").map(|p| p.host.as_str()),
        Some("existing.internal")
    );
    assert_eq!(
        destination.find("beta").map(|p| p.host.as_str()),
        Some("beta.internal")
    );

    // The merge persisted: reopening sees both sessions.
    let reopened = SessionStore::open(dir.join("dest.json")).expect("reopen dest");
    assert_eq!(reopened.sessions().len(), 2);
}

#[cfg(unix)]
#[test]
fn bare_relative_store_does_not_chmod_working_directory() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    const CHILD_ENV: &str = "OPENXTERM_BARE_RELATIVE_STORE_CHILD";
    if std::env::var_os(CHILD_ENV).is_some() {
        let mut store = SessionStore::open(PathBuf::from("sessions.json")).expect("open store");
        store
            .add(SessionProfile::ssh("alpha", "alpha.internal", "deploy"))
            .expect("save relative store");
        return;
    }

    let directory = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-relative-store-mode", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("test directory");
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755))
        .expect("set initial mode");

    let status = Command::new(std::env::current_exe().expect("test executable"))
        .arg("--exact")
        .arg("bare_relative_store_does_not_chmod_working_directory")
        .env(CHILD_ENV, "1")
        .current_dir(&directory)
        .status()
        .expect("run isolated child");

    assert!(status.success());
    assert_eq!(
        std::fs::metadata(&directory)
            .expect("working directory metadata")
            .permissions()
            .mode()
            & 0o777,
        0o755,
        "saving a bare relative store must not chmod the working directory"
    );
    std::fs::remove_dir_all(directory).expect("remove test directory");
}

#[test]
fn export_accepts_a_bare_relative_file_name() {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-relative-export", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut source = SessionStore::open(dir.join("source.json")).expect("open source");
    source
        .add(SessionProfile::ssh("alpha", "alpha.internal", "deploy"))
        .expect("add alpha");

    let relative = PathBuf::from(format!(
        ".openxterm-relative-export-{}.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&relative);
    source.export_to(&relative).expect("relative export");
    assert!(relative.is_file());
    std::fs::remove_file(relative).expect("remove relative export");
}

#[test]
fn group_membership_and_rename_move_sessions() {
    let path = temp_store_path("group_rename");
    let mut store = SessionStore::open(&path).expect("open");
    store
        .add(SessionProfile::ssh("a", "a.host", "u").with_folder("prod"))
        .expect("add a");
    store
        .add(SessionProfile::ssh("b", "b.host", "u").with_folder("prod"))
        .expect("add b");
    store
        .add(SessionProfile::ssh("c", "c.host", "u").with_folder("staging"))
        .expect("add c");

    assert_eq!(store.sessions_in_group("prod"), vec!["a", "b"]);
    assert_eq!(store.sessions_in_group("staging"), vec!["c"]);

    // Rename prod -> production moves both members and persists.
    assert_eq!(store.rename_group("prod", "production").expect("rename"), 2);
    assert!(store.sessions_in_group("prod").is_empty());
    assert_eq!(store.sessions_in_group("production"), vec!["a", "b"]);
    let reloaded = SessionStore::open(&path).expect("reload");
    assert_eq!(reloaded.sessions_in_group("production"), vec!["a", "b"]);

    // Empty target ungroups the members.
    assert_eq!(store.rename_group("staging", "").expect("ungroup"), 1);
    assert!(store.sessions_in_group("staging").is_empty());
    assert_eq!(store.find("c").and_then(|s| s.folder.clone()), None);

    // Renaming an unknown group moves nothing.
    assert_eq!(store.rename_group("nope", "x").expect("noop"), 0);
}

#[test]
fn renaming_into_an_existing_group_merges_members() {
    let path = temp_store_path("group_merge");
    let mut store = SessionStore::open(&path).expect("open");
    store
        .add(SessionProfile::ssh("a", "a.host", "u").with_folder("old"))
        .expect("add a");
    store
        .add(SessionProfile::ssh("b", "b.host", "u").with_folder("keep"))
        .expect("add b");

    // Renaming "old" -> "keep" merges its member into the existing group.
    assert_eq!(store.rename_group("old", "keep").expect("merge"), 1);
    assert!(store.sessions_in_group("old").is_empty());
    assert_eq!(store.sessions_in_group("keep"), vec!["a", "b"]);
}

#[test]
fn set_session_group_moves_and_ungroups_and_lists_names() {
    let path = temp_store_path("set_group");
    let mut store = SessionStore::open(&path).expect("open");
    store
        .add(SessionProfile::ssh("a", "a.host", "u").with_folder("prod"))
        .expect("add a");
    store
        .add(SessionProfile::ssh("b", "b.host", "u"))
        .expect("add b");

    assert_eq!(store.group_names(), vec!["prod"]);

    // Move b into a new group.
    assert!(store.set_session_group("b", "staging").expect("move b"));
    assert_eq!(store.group_names(), vec!["prod", "staging"]);
    assert_eq!(store.sessions_in_group("staging"), vec!["b"]);

    // No-op when the target is unchanged.
    assert!(!store.set_session_group("b", "staging").expect("noop"));

    // Empty target ungroups; persistence survives a reload.
    assert!(store.set_session_group("a", "").expect("ungroup a"));
    let reloaded = SessionStore::open(&path).expect("reload");
    assert_eq!(reloaded.group_names(), vec!["staging"]);
    assert_eq!(reloaded.find("a").and_then(|s| s.folder.clone()), None);

    // Unknown session is a no-op, not an error.
    assert!(!store.set_session_group("ghost", "x").expect("unknown"));
}

#[test]
fn a_tunnel_marked_to_start_at_launch_stays_marked_after_reload() {
    let path = temp_store_path("tunnel_at_launch");
    let mut store = SessionStore::open(&path).expect("open");
    let mut db = SessionProfile::ssh("db", "db.host", "u");
    db.port_forwards
        .push(openxterm::tunnels::PortForward::local(
            5432,
            "localhost",
            5432,
        ));
    store.add(db).expect("add db");
    store
        .add(SessionProfile::ssh("bare", "bare.host", "u"))
        .expect("add bare");

    assert!(store.set_tunnel_at_launch("db", true).expect("mark"));
    assert!(!store.set_tunnel_at_launch("db", true).expect("noop"));
    assert!(
        !store
            .set_tunnel_at_launch("bare", true)
            .expect("no forwards"),
        "nothing to bring up"
    );
    assert!(!store.set_tunnel_at_launch("ghost", true).expect("unknown"));

    let reloaded = SessionStore::open(&path).expect("reload");
    assert!(reloaded.find("db").expect("db").start_tunnel_at_launch);
    assert!(!reloaded.find("bare").expect("bare").start_tunnel_at_launch);
}

#[test]
fn move_session_reorders_and_adopts_target_group() {
    let path = temp_store_path("move_session");
    let mut store = SessionStore::open(&path).expect("open");
    store.add(SessionProfile::ssh("a", "a.h", "u")).expect("a");
    store.add(SessionProfile::ssh("b", "b.h", "u")).expect("b");
    store
        .add(SessionProfile::ssh("c", "c.h", "u").with_folder("prod"))
        .expect("c");

    // Move a to sit after c -> a joins "prod" and lands right after c.
    assert!(store.move_session("a", "c", true).expect("move"));
    assert_eq!(store.sessions_in_group("prod"), vec!["c", "a"]);
    let order: Vec<&str> = store.sessions().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(order, ["b", "c", "a"]);

    // Dropping before b (ungrouped) moves a back out of the group.
    assert!(store.move_session("a", "b", false).expect("move2"));
    assert_eq!(store.find("a").and_then(|s| s.folder.clone()), None);
    let order: Vec<&str> = store.sessions().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(order, ["a", "b", "c"]);

    // No-ops.
    assert!(!store.move_session("a", "a", true).expect("self"));
    assert!(!store.move_session("ghost", "b", true).expect("missing"));
}

#[test]
fn group_sessions_joins_or_creates_a_group() {
    let path = temp_store_path("group_sessions");
    let mut store = SessionStore::open(&path).expect("open");
    store.add(SessionProfile::ssh("a", "a.h", "u")).expect("a");
    store.add(SessionProfile::ssh("b", "b.h", "u")).expect("b");
    store
        .add(SessionProfile::ssh("c", "c.h", "u").with_folder("prod"))
        .expect("c");

    // Drop a onto b (both ungrouped) -> new group named "New group".
    assert!(store.group_sessions("a", "b", "New group").expect("group"));
    assert_eq!(store.sessions_in_group("New group"), vec!["b", "a"]);

    // Drop a onto c (grouped) -> a joins "prod"; the provided name is unused.
    assert!(store.group_sessions("a", "c", "ignored").expect("join"));
    assert_eq!(store.sessions_in_group("prod"), vec!["c", "a"]);
    assert!(store.sessions_in_group("New group") == vec!["b"]);
}
