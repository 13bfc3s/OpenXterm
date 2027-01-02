//! A navigable directory browser for the SFTP/local file workspace.
//!
//! The browser walks any [`FileSystem`] implementation. [`LocalFileSystem`]
//! backs the local panel today; an SFTP transport can implement the same
//! trait to reuse the browser and its UI unchanged.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::sftp::{RemoteEntry, RemoteEntryKind, RemotePath};

/// The mode as `chmod` takes it. Windows has none.
fn permission_bits(metadata: &fs::Metadata) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(format!("{:o}", metadata.permissions().mode() & 0o7777))
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        None
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    Directory,
    File,
    Symlink,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirEntryInfo {
    pub name: String,
    pub kind: EntryKind,
    pub size: u64,
    pub permissions: Option<String>,
    pub symlink_target: Option<String>,
    pub modified: Option<SystemTime>,
}

impl DirEntryInfo {
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }

    pub fn display_name(&self) -> String {
        self.symlink_target.as_ref().map_or_else(
            || self.name.clone(),
            |target| format!("{} -> {target}", self.name),
        )
    }
}

/// The minimal filesystem surface the browser needs. Implemented by
/// [`LocalFileSystem`] now; an SFTP client can implement it later.
pub trait FileSystem {
    fn list_dir(&self, path: &Path) -> io::Result<Vec<DirEntryInfo>>;
    fn home_dir(&self) -> PathBuf;
}

/// SFTP listing surface used by [`SftpFileSystem`]. A real SSH/SFTP
/// transport implements this while tests can provide deterministic fakes.
pub trait SftpListingProvider: Send {
    fn list_dir(&self, path: &RemotePath) -> io::Result<Vec<RemoteEntry>>;
}

/// Adapts remote SFTP listings to the generic browser surface.
pub struct SftpFileSystem {
    session_name: String,
    home: RemotePath,
    provider: Box<dyn SftpListingProvider>,
}

impl SftpFileSystem {
    pub fn new(
        session_name: String,
        home: RemotePath,
        provider: Box<dyn SftpListingProvider>,
    ) -> Self {
        Self {
            session_name,
            home,
            provider,
        }
    }

    pub fn session_name(&self) -> &str {
        &self.session_name
    }
}

impl FileSystem for SftpFileSystem {
    fn list_dir(&self, path: &Path) -> io::Result<Vec<DirEntryInfo>> {
        let remote_path = RemotePath::new(path.to_string_lossy())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid remote path"))?;
        self.provider
            .list_dir(&remote_path)
            .map(|entries| entries.into_iter().map(remote_entry_to_dir_entry).collect())
    }

    fn home_dir(&self) -> PathBuf {
        PathBuf::from(self.home.as_str())
    }
}

/// `name` inside `folder`, which is this computer's or a server's.
///
/// Windows joins with `\`, which no server takes for a separator. Its own
/// folders start with a drive or a share, so one that starts with `/` is a
/// server's.
pub fn child_of(folder: &Path, name: &str) -> PathBuf {
    match folder.to_str() {
        Some(server) if cfg!(windows) && server.starts_with('/') => {
            PathBuf::from(format!("{}/{name}", server.trim_end_matches('/')))
        }
        _ => folder.join(name),
    }
}

/// Reduce a remote listing entry to the browser's generic shape.
pub fn remote_entry_to_dir_entry(entry: RemoteEntry) -> DirEntryInfo {
    let kind = match entry.kind {
        RemoteEntryKind::Directory => EntryKind::Directory,
        RemoteEntryKind::File => EntryKind::File,
        RemoteEntryKind::Symlink => EntryKind::Symlink,
    };
    DirEntryInfo {
        name: entry.display_name(),
        kind,
        size: entry.size(),
        permissions: entry.permissions_octal(),
        symlink_target: entry
            .symlink_target()
            .map(|target| target.as_str().to_string()),
        modified: entry.modified(),
    }
}

/// Browses the local machine's filesystem.
#[derive(Debug, Default)]
pub struct LocalFileSystem;

impl FileSystem for LocalFileSystem {
    fn list_dir(&self, path: &Path) -> io::Result<Vec<DirEntryInfo>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let file_type = entry.file_type()?;
            let kind = if file_type.is_dir() {
                EntryKind::Directory
            } else if file_type.is_symlink() {
                EntryKind::Symlink
            } else if file_type.is_file() {
                EntryKind::File
            } else {
                EntryKind::Other
            };
            let metadata = entry.metadata().ok();
            // The same octal spelling the remote side produces from `ls -la`
            // (`RemoteEntry::permissions_octal`), so the Permissions column
            // reads the same whichever machine the row came from. The mode is
            // masked to the permission bits: the file-type bits are already
            // carried by `kind`.
            let permissions = metadata
                .as_ref()
                .and_then(|metadata| permission_bits(metadata));
            // Only a symlink has one, and only then is the extra syscall paid.
            let symlink_target = (kind == EntryKind::Symlink)
                .then(|| fs::read_link(entry.path()).ok())
                .flatten()
                .map(|target| target.to_string_lossy().into_owned());
            entries.push(DirEntryInfo {
                name,
                kind,
                size: metadata.as_ref().map(|m| m.len()).unwrap_or(0),
                permissions,
                symlink_target,
                modified: metadata.and_then(|m| m.modified().ok()),
            });
        }
        Ok(entries)
    }

    fn home_dir(&self) -> PathBuf {
        crate::user_folders::home().unwrap_or_else(|| PathBuf::from("/"))
    }
}

/// A navigation the user asked for, as a destination rather than an action.
///
/// Resolving one is pure — see [`FileBrowser::resolve`] — which is what lets a
/// remote pane work out *where* it is going before deciding *how* to get
/// there. A local pane lists it inline; a remote pane sends the target to a
/// worker and draws a spinner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Nav<'a> {
    /// Re-read the current directory.
    Refresh,
    /// The parent directory.
    Up,
    /// The filesystem's home directory.
    Home,
    /// A named child of the current directory.
    Enter(&'a str),
    /// An absolute path.
    To(&'a Path),
}

/// Stateful browser: current path, listing, and view options.
///
/// Two modes. A *direct* browser owns a [`FileSystem`] and lists inline — the
/// local pane, where a listing is a `read_dir` and costs nothing worth
/// deferring. A *deferred* browser owns no filesystem: its listings arrive
/// from somewhere else through [`FileBrowser::apply_listing`]. That is the
/// remote pane, where every listing is an `sftp` process and doing it inline
/// froze the window.
pub struct FileBrowser {
    /// `None` for a deferred browser. Its absence is what makes the blocking
    /// paths structurally unavailable rather than merely unused.
    fs: Option<Box<dyn FileSystem + Send>>,
    /// Home for a deferred browser, which has no filesystem to ask.
    deferred_home: PathBuf,
    path: PathBuf,
    entries: Vec<DirEntryInfo>,
    show_hidden: bool,
    error: Option<String>,
    selected_path: Option<PathBuf>,
}

impl FileBrowser {
    /// Open a browser at the filesystem's home directory, listing it now.
    pub fn new(fs: Box<dyn FileSystem + Send>) -> Self {
        let path = fs.home_dir();
        let mut browser = Self {
            fs: Some(fs),
            deferred_home: path.clone(),
            path,
            entries: Vec::new(),
            show_hidden: false,
            error: None,
            selected_path: None,
        };
        browser.refresh();
        browser
    }

    pub fn local() -> Self {
        Self::new(Box::new(LocalFileSystem))
    }

    /// A browser with no filesystem of its own: empty at `path` until
    /// [`Self::apply_listing`] fills it.
    ///
    /// Costs nothing and contacts nothing, so the window it belongs to can be
    /// on screen before the first byte of the listing has been asked for.
    pub fn deferred(path: impl Into<PathBuf>, home: impl Into<PathBuf>) -> Self {
        Self {
            fs: None,
            deferred_home: home.into(),
            path: path.into(),
            entries: Vec::new(),
            show_hidden: false,
            error: None,
            selected_path: None,
        }
    }

    /// Whether this browser lists inline. False for a deferred one, whose
    /// navigation the caller must route through a worker.
    pub fn is_direct(&self) -> bool {
        self.fs.is_some()
    }

    /// Where `nav` leads from here, without listing anything.
    ///
    /// `None` only for [`Nav::Up`] at the filesystem root.
    pub fn resolve(&self, nav: Nav<'_>) -> Option<PathBuf> {
        match nav {
            Nav::Refresh => Some(self.path.clone()),
            Nav::Up => self.path.parent().map(Path::to_path_buf),
            Nav::Home => Some(self.home()),
            Nav::Enter(name) => Some(self.child(name)),
            Nav::To(path) => Some(path.to_path_buf()),
        }
    }

    /// The home directory: the filesystem's for a direct browser, the one it
    /// was built with for a deferred one.
    pub fn home(&self) -> PathBuf {
        match &self.fs {
            Some(fs) => fs.home_dir(),
            None => self.deferred_home.clone(),
        }
    }

    /// Install a listing that arrived from elsewhere.
    ///
    /// Moves to `path` and replaces the entries, exactly as a successful
    /// inline listing would. The selection is dropped because it named an
    /// entry of the directory being left.
    pub fn apply_listing(&mut self, path: impl Into<PathBuf>, entries: Vec<DirEntryInfo>) {
        self.path = path.into();
        self.entries = entries;
        self.error = None;
        self.selected_path = None;
    }

    /// Show `entry` in `parent` straight away, replacing one of the same
    /// name, when `parent` is the folder on screen. For a transfer that just
    /// finished: the next listing confirms it, but over a slow link that
    /// listing is a round trip away, and the file is known to be there now.
    pub fn note_entry(&mut self, parent: &Path, entry: DirEntryInfo) {
        if parent != self.path {
            return;
        }
        match self
            .entries
            .iter_mut()
            .find(|known| known.name == entry.name)
        {
            Some(known) => *known = entry,
            None => self.entries.push(entry),
        }
    }

    /// Take `name` out of `parent` straight away, when `parent` is the folder
    /// on screen: an entry just moved elsewhere. Clears the selection if it
    /// named that entry.
    pub fn forget_entry(&mut self, parent: &Path, name: &str) {
        if parent != self.path {
            return;
        }
        self.entries.retain(|entry| entry.name != name);
        if self.selected_path.as_deref() == Some(child_of(parent, name).as_path()) {
            self.selected_path = None;
        }
    }

    /// Record the home directory a deferred browser was told about.
    ///
    /// A deferred browser is created before the far side has said where home
    /// is, so it starts with a placeholder. Without this the Home button would
    /// keep going to that placeholder for the life of the browser.
    pub fn set_deferred_home(&mut self, home: impl Into<PathBuf>) {
        self.deferred_home = home.into();
    }

    /// Record that a listing for `path` failed.
    ///
    /// The previous listing is kept, matching [`Self::refresh`]: a failure
    /// should not blank a pane the user was reading.
    pub fn fail_listing(&mut self, message: impl Into<String>) {
        self.error = Some(message.into());
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The path of the entry `name` in the folder on screen.
    pub fn child(&self, name: &str) -> PathBuf {
        child_of(&self.path, name)
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn selected_path(&self) -> Option<&Path> {
        self.selected_path.as_deref()
    }

    pub fn show_hidden(&self) -> bool {
        self.show_hidden
    }

    pub fn set_show_hidden(&mut self, show: bool) {
        self.show_hidden = show;
    }

    /// Entries under the current path, directories first, each group
    /// sorted case-insensitively; hidden entries filtered per the toggle.
    pub fn entries(&self) -> Vec<&DirEntryInfo> {
        let mut visible: Vec<&DirEntryInfo> = self
            .entries
            .iter()
            .filter(|entry| self.show_hidden || !entry.is_hidden())
            .collect();
        visible.sort_by(|a, b| {
            let a_dir = a.kind == EntryKind::Directory;
            let b_dir = b.kind == EntryKind::Directory;
            b_dir
                .cmp(&a_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        visible
    }

    pub fn select_entry(&mut self, name: &str) -> io::Result<()> {
        if self.entries.iter().any(|entry| entry.name == name) {
            self.selected_path = Some(self.child(name));
            self.error = None;
            Ok(())
        } else {
            let message = format!(
                "cannot select {}: no such entry",
                self.child(name).display()
            );
            self.error = Some(message.clone());
            Err(io::Error::new(io::ErrorKind::NotFound, message))
        }
    }

    /// Re-read the current directory. On failure the previous listing is
    /// kept and the error is surfaced via [`FileBrowser::error`].
    pub fn refresh(&mut self) {
        let Some(fs) = self.fs.as_ref() else { return };
        match fs.list_dir(&self.path) {
            Ok(entries) => {
                self.entries = entries;
                self.error = None;
                self.selected_path = None;
            }
            Err(error) => {
                self.error = Some(format!("cannot read {}: {error}", self.path.display()));
            }
        }
    }

    /// Descend into a child directory of the current path.
    pub fn enter(&mut self, name: &str) {
        let Some(fs) = self.fs.as_ref() else { return };
        let target = self.child(name);
        match fs.list_dir(&target) {
            Ok(entries) => {
                self.path = target;
                self.entries = entries;
                self.error = None;
                self.selected_path = None;
            }
            Err(error) => {
                self.error = Some(format!("cannot open {}: {error}", target.display()));
            }
        }
    }

    /// Go to the parent directory. Returns false at the filesystem root.
    pub fn go_up(&mut self) -> bool {
        if self.fs.is_none() {
            return false;
        }
        let Some(parent) = self.path.parent().map(Path::to_path_buf) else {
            return false;
        };
        self.path = parent;
        self.refresh();
        true
    }

    /// Jump to an absolute path.
    pub fn go_to(&mut self, path: impl Into<PathBuf>) {
        let Some(fs) = self.fs.as_ref() else { return };
        let target = path.into();
        match fs.list_dir(&target) {
            Ok(entries) => {
                self.path = target;
                self.entries = entries;
                self.error = None;
                self.selected_path = None;
            }
            Err(error) => {
                self.error = Some(format!("cannot open {}: {error}", target.display()));
            }
        }
    }

    pub fn go_home(&mut self) {
        let home = self.home();
        self.go_to(home);
    }
}

/// Human-readable size like `4.2 KiB`.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}
