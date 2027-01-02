use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use openxterm::file_browser::{
    format_size, DirEntryInfo, EntryKind, FileBrowser, FileSystem, LocalFileSystem, Nav,
    SftpFileSystem, SftpListingProvider,
};
use openxterm::sessions::SessionProfile;
use openxterm::sftp::{
    OpenSshSftpListingProvider, RemoteEntry, RemoteEntryKind, RemotePath, SftpBatchRunner,
    SftpConnectionPlan,
};

fn temp_tree(test_name: &str) -> PathBuf {
    let root = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-fb-{test_name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("beta_dir")).expect("mkdir beta");
    std::fs::create_dir_all(root.join("Alpha_dir")).expect("mkdir alpha");
    std::fs::write(root.join("zeta.txt"), b"hello").expect("write zeta");
    std::fs::write(root.join("Apple.log"), b"0123456789").expect("write apple");
    std::fs::write(root.join(".hidden"), b"x").expect("write hidden");
    root
}

fn names(browser: &FileBrowser) -> Vec<String> {
    browser
        .entries()
        .iter()
        .map(|entry| entry.name.clone())
        .collect()
}

#[test]
fn listing_sorts_directories_first_and_hides_dotfiles_by_default() {
    let root = temp_tree("sorting");
    let mut browser = FileBrowser::local();
    browser.go_to(&root);

    assert_eq!(
        names(&browser),
        vec!["Alpha_dir", "beta_dir", "Apple.log", "zeta.txt"]
    );

    browser.set_show_hidden(true);
    assert!(names(&browser).contains(&".hidden".to_string()));
}

#[test]
fn navigation_descends_ascends_and_reports_errors_without_losing_state() {
    let root = temp_tree("navigation");
    let mut browser = FileBrowser::local();
    browser.go_to(&root);

    browser.enter("beta_dir");
    assert_eq!(browser.path(), root.join("beta_dir"));
    assert!(browser.entries().is_empty());
    assert!(browser.error().is_none());

    assert!(browser.go_up());
    assert_eq!(browser.path(), root);

    // Entering a missing directory keeps the current path and lists an error.
    browser.enter("does_not_exist");
    assert_eq!(browser.path(), root);
    assert!(browser.error().is_some());
    assert_eq!(names(&browser).len(), 4);
}

#[test]
fn only_a_directory_with_a_parent_offers_a_way_up() {
    // This is what decides whether a listing draws its `..` row: every pane
    // asks `resolve(Nav::Up)` (or the `path().parent()` it is built on), and
    // `None` means the filesystem root, where there is nowhere to go.
    let root = temp_tree("nav-up-root");
    let mut browser = FileBrowser::local();
    browser.go_to(root.join("beta_dir"));

    let up = browser
        .resolve(Nav::Up)
        .expect("a nested directory has a parent");
    assert_eq!(up, root);

    let mut at_root = FileBrowser::local();
    at_root.go_to("/");
    assert_eq!(
        at_root.resolve(Nav::Up),
        None,
        "the filesystem root must offer no way up, or the row would go nowhere"
    );
    // Refresh and Enter still resolve at the root: only Up is absent.
    assert_eq!(at_root.resolve(Nav::Refresh), Some(PathBuf::from("/")));
    assert_eq!(
        at_root.resolve(Nav::Enter("etc")),
        Some(PathBuf::from("/etc"))
    );
}

#[test]
fn entries_expose_kind_and_size() {
    let root = temp_tree("metadata");
    let mut browser = FileBrowser::local();
    browser.go_to(&root);

    let entries = browser.entries();
    let apple = entries
        .iter()
        .find(|entry| entry.name == "Apple.log")
        .expect("apple present");
    assert_eq!(apple.kind, EntryKind::File);
    assert_eq!(apple.size, 10);

    let alpha = entries
        .iter()
        .find(|entry| entry.name == "Alpha_dir")
        .expect("alpha present");
    assert_eq!(alpha.kind, EntryKind::Directory);
}

#[test]
fn local_filesystem_home_falls_back_sanely_and_sizes_format() {
    let home = LocalFileSystem.home_dir();
    assert!(home.is_absolute());

    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(2048), "2.0 KiB");
    assert_eq!(format_size(5 * 1024 * 1024), "5.0 MiB");
}

#[derive(Default)]
struct FakeSftpProvider {
    listings: BTreeMap<String, Vec<RemoteEntry>>,
}

impl FakeSftpProvider {
    fn with_listing(mut self, path: &str, entries: Vec<RemoteEntry>) -> Self {
        self.listings.insert(path.to_string(), entries);
        self
    }
}

impl SftpListingProvider for FakeSftpProvider {
    fn list_dir(&self, path: &RemotePath) -> io::Result<Vec<RemoteEntry>> {
        self.listings
            .get(path.as_str())
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.as_str().to_string()))
    }
}

fn remote_entry(path: &str, kind: RemoteEntryKind, size: u64) -> RemoteEntry {
    RemoteEntry::new(RemotePath::new(path).expect("remote path"), kind).with_size(size)
}

#[test]
fn sftp_filesystem_adapts_remote_entries_to_browser_entries() {
    let provider = FakeSftpProvider::default().with_listing(
        "/home/deploy",
        vec![
            remote_entry("/home/deploy/releases", RemoteEntryKind::Directory, 0),
            remote_entry("/home/deploy/app.log", RemoteEntryKind::File, 4096),
            remote_entry("/home/deploy/current", RemoteEntryKind::Symlink, 0),
        ],
    );
    let fs = SftpFileSystem::new(
        "prod".to_string(),
        RemotePath::new("/home/deploy").expect("home"),
        Box::new(provider),
    );

    assert_eq!(fs.session_name(), "prod");
    assert_eq!(fs.home_dir(), Path::new("/home/deploy"));

    let entries = fs.list_dir(Path::new("/home/deploy")).expect("listing");

    assert_eq!(
        entries,
        vec![
            DirEntryInfo {
                name: "releases".to_string(),
                kind: EntryKind::Directory,
                size: 0,
                permissions: None,
                symlink_target: None,
                modified: None,
            },
            DirEntryInfo {
                name: "app.log".to_string(),
                kind: EntryKind::File,
                size: 4096,
                permissions: None,
                symlink_target: None,
                modified: None,
            },
            DirEntryInfo {
                name: "current".to_string(),
                kind: EntryKind::Symlink,
                size: 0,
                permissions: None,
                symlink_target: None,
                modified: None,
            },
        ]
    );
}

#[test]
fn browser_can_navigate_an_sftp_filesystem_without_local_paths() {
    let provider = FakeSftpProvider::default()
        .with_listing(
            "/",
            vec![remote_entry("/srv", RemoteEntryKind::Directory, 0)],
        )
        .with_listing(
            "/srv",
            vec![remote_entry("/srv/www", RemoteEntryKind::Directory, 0)],
        );
    let fs = SftpFileSystem::new(
        "prod".to_string(),
        RemotePath::new("/").unwrap(),
        Box::new(provider),
    );
    let mut browser = FileBrowser::new(Box::new(fs));

    assert_eq!(browser.path(), Path::new("/"));
    assert_eq!(names(&browser), vec!["srv"]);

    browser.enter("srv");

    assert_eq!(browser.path(), Path::new("/srv"));
    assert_eq!(names(&browser), vec!["www"]);
}

#[derive(Default)]
struct RecordingSftpRunner {
    stdout: String,
}

impl SftpBatchRunner for RecordingSftpRunner {
    fn run_batch(&self, plan: &SftpConnectionPlan, batch: &str) -> io::Result<String> {
        assert_eq!(plan.program(), "sftp");
        assert_eq!(
            plan.args().last().map(String::as_str),
            Some("deploy@files.internal")
        );
        assert_eq!(batch, "ls -la /srv/www\n");
        Ok(self.stdout.clone())
    }
}

#[test]
fn openssh_sftp_listing_provider_runs_batch_and_feeds_browser_adapter() {
    let listing = "drwxr-xr-x    3 deploy   deploy       4096 Jul  7 20:11 releases\n\
-rw-r-----    1 deploy   deploy       8192 Jul  8 09:30 app.log\n";
    let profile = SessionProfile::ssh("prod", "files.internal", "deploy");
    let plan = SftpConnectionPlan::from_profile(&profile).expect("sftp plan");
    let provider = OpenSshSftpListingProvider::with_runner(
        plan,
        RecordingSftpRunner {
            stdout: listing.to_string(),
        },
    );
    let fs = SftpFileSystem::new(
        "prod".to_string(),
        RemotePath::new("/srv/www").expect("home"),
        Box::new(provider),
    );

    let entries = fs.list_dir(Path::new("/srv/www")).expect("listing");

    assert_eq!(entries[0].name, "releases");
    assert_eq!(entries[0].kind, EntryKind::Directory);
    assert_eq!(entries[1].name, "app.log");
    assert_eq!(entries[1].kind, EntryKind::File);
    assert_eq!(entries[1].size, 8192);
    assert_eq!(entries[0].permissions, Some("755".to_string()));
    assert_eq!(entries[1].permissions, Some("640".to_string()));
}

#[test]
fn sftp_filesystem_preserves_symlink_targets_for_remote_browser_rows() {
    let provider = FakeSftpProvider::default().with_listing(
        "/srv/www",
        vec![RemoteEntry::new(
            RemotePath::new("/srv/www/current").expect("remote path"),
            RemoteEntryKind::Symlink,
        )
        .with_symlink_target(RemotePath::new("/srv/releases/2026-07-09").expect("target"))],
    );
    let fs = SftpFileSystem::new(
        "prod".to_string(),
        RemotePath::new("/srv/www").expect("home"),
        Box::new(provider),
    );

    let entries = fs.list_dir(Path::new("/srv/www")).expect("listing");

    assert_eq!(entries[0].name, "current");
    assert_eq!(entries[0].kind, EntryKind::Symlink);
    assert_eq!(
        entries[0].symlink_target.as_deref(),
        Some("/srv/releases/2026-07-09")
    );
    assert_eq!(
        entries[0].display_name(),
        "current -> /srv/releases/2026-07-09"
    );
}

#[cfg(unix)]
#[test]
fn a_local_listing_carries_the_columns_the_remote_one_shows() {
    // The local pane draws the same five columns as the remote pane, and it
    // can only do that from data the lister collects. Size and modified time
    // were always gathered; permissions and the symlink target were dropped on
    // the floor while the metadata handle was in scope, so the Permissions
    // column would have been an em dash on every row.
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-fb-local-columns", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("mkdir root");
    std::fs::write(root.join("plain.txt"), b"0123456789").expect("write file");
    std::fs::set_permissions(
        root.join("plain.txt"),
        std::fs::Permissions::from_mode(0o640),
    )
    .expect("chmod");
    std::os::unix::fs::symlink(root.join("plain.txt"), root.join("link")).expect("symlink");

    let entries = LocalFileSystem
        .list_dir(&root)
        .expect("the temp tree lists");
    let by_name = |name: &str| -> DirEntryInfo {
        entries
            .iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("{name} missing from the listing"))
            .clone()
    };

    let plain = by_name("plain.txt");
    assert_eq!(plain.size, 10, "size comes from the filesystem");
    assert!(
        plain.modified.is_some(),
        "modified comes from the filesystem"
    );
    // Octal, masked to the permission bits, so it reads the same as the remote
    // side's `permissions_octal`.
    assert_eq!(plain.permissions.as_deref(), Some("640"));
    assert_eq!(plain.symlink_target, None);

    let link = by_name("link");
    assert_eq!(link.kind, EntryKind::Symlink);
    assert_eq!(
        link.symlink_target.as_deref(),
        Some(root.join("plain.txt").to_string_lossy().as_ref()),
        "a symlink names its target, so display_name can render the arrow"
    );
    assert!(
        link.display_name().contains(" -> "),
        "the local pane renders the arrow the remote pane already did"
    );

    let _ = std::fs::remove_dir_all(&root);
}

fn file_entry(name: &str, size: u64) -> DirEntryInfo {
    DirEntryInfo {
        name: name.to_string(),
        kind: EntryKind::File,
        size,
        permissions: None,
        symlink_target: None,
        modified: None,
    }
}

/// A finished upload shows in the folder on screen before the next listing
/// arrives, and only there.
#[test]
fn a_noted_entry_appears_in_the_folder_on_screen() {
    let mut browser = FileBrowser::deferred("/srv", "/home/user");
    browser.apply_listing("/srv", vec![file_entry("a.txt", 1)]);

    browser.note_entry(Path::new("/srv"), file_entry("b.txt", 5));
    browser.note_entry(Path::new("/srv/docs"), file_entry("c.txt", 5));
    assert_eq!(names(&browser), ["a.txt", "b.txt"]);

    // An overwrite replaces the row rather than adding a second one.
    browser.note_entry(Path::new("/srv"), file_entry("a.txt", 9));
    assert_eq!(names(&browser), ["a.txt", "b.txt"]);
    assert_eq!(browser.entries()[0].size, 9);
}

#[test]
fn a_forgotten_entry_leaves_the_folder_on_screen() {
    let mut browser = FileBrowser::deferred("/srv", "/home/user");
    browser.apply_listing("/srv", vec![file_entry("a.txt", 1), file_entry("b.txt", 1)]);
    browser.select_entry("a.txt").unwrap();

    browser.forget_entry(Path::new("/elsewhere"), "b.txt");
    browser.forget_entry(Path::new("/srv"), "a.txt");
    assert_eq!(names(&browser), ["b.txt"]);
    assert_eq!(browser.selected_path(), None);
}
