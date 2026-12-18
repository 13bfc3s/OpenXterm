//! Linux-oriented helpers for private, atomic application state.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use rustix::fd::OwnedFd;
use rustix::fs::{
    fchmod, fstat, fsync, mkdirat, openat, renameat, unlinkat, AtFlags, FileType, Mode, OFlags, CWD,
};

const PRIVATE_DIR_MODE: Mode = Mode::RWXU;
const PRIVATE_FILE_MODE: Mode = Mode::RUSR.union(Mode::WUSR);
const DIRECTORY_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

fn io_error(error: rustix::io::Errno) -> io::Error {
    error.into()
}

fn random_suffix() -> io::Result<String> {
    let mut nonce = [0u8; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut nonce)?;
    Ok(nonce.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Traverse `path` one component at a time from an anchored descriptor.
/// Every component is opened with `O_NOFOLLOW|O_DIRECTORY`, so no pathname
/// check can be exchanged for a symlink between validation and use.
///
/// The one symlink followed is one only root could have made or can change:
/// it sits in a root-owned directory that nobody else can write. `/home`
/// linked to `/var/home` (Fedora Silverblue) or to another disk is such a
/// link, and refusing it meant a home reached through it could hold no
/// session, setting or workspace. Anyone able to plant a link in a directory
/// like that is root already. Links anywhere else are still refused.
fn open_directory(path: &Path, create: bool) -> io::Result<OwnedFd> {
    let start = if path.is_absolute() {
        Path::new("/")
    } else {
        Path::new(".")
    };
    let current = openat(CWD, start, DIRECTORY_FLAGS, Mode::empty()).map_err(io_error)?;
    walk_directory(current, path, create, 0)
}

/// How many root-owned links one path may pass through, as the kernel's own
/// limit stops a loop.
const MAX_TRUSTED_LINKS: usize = 8;

fn walk_directory(
    mut current: OwnedFd,
    path: &Path,
    create: bool,
    links: usize,
) -> io::Result<OwnedFd> {
    for component in path.components() {
        let name = match component {
            Component::RootDir | Component::CurDir => continue,
            Component::ParentDir => Path::new("..").as_os_str(),
            Component::Normal(name) => name,
            Component::Prefix(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "unsupported private storage path prefix",
                ));
            }
        };

        match openat(&current, name, DIRECTORY_FLAGS, Mode::empty()) {
            Ok(next) => current = next,
            Err(error) if create && error == rustix::io::Errno::NOENT => {
                match mkdirat(&current, name, PRIVATE_DIR_MODE) {
                    Ok(()) => {}
                    Err(error) if error == rustix::io::Errno::EXIST => {}
                    Err(error) => return Err(io_error(error)),
                }
                current =
                    openat(&current, name, DIRECTORY_FLAGS, Mode::empty()).map_err(io_error)?;
            }
            Err(error)
                if (error == rustix::io::Errno::LOOP || error == rustix::io::Errno::NOTDIR)
                    && links < MAX_TRUSTED_LINKS =>
            {
                let Some(target) = trusted_link_target(&current, name)? else {
                    return Err(io_error(error));
                };
                let from = if target.is_absolute() {
                    openat(CWD, Path::new("/"), DIRECTORY_FLAGS, Mode::empty()).map_err(io_error)?
                } else {
                    rustix::io::dup(&current).map_err(io_error)?
                };
                // The link's target must already exist: only the part of the
                // path past it is created.
                current = walk_directory(from, &target, false, links + 1)?;
            }
            Err(error) => return Err(io_error(error)),
        }
    }
    Ok(current)
}

/// Where the link `name` in `directory` points, if it is one only root
/// controls: a root-owned link in a root-owned directory with no group or
/// other write permission. `None` for anything else, which stays refused.
fn trusted_link_target(directory: &OwnedFd, name: &std::ffi::OsStr) -> io::Result<Option<PathBuf>> {
    let parent = fstat(directory).map_err(io_error)?;
    let shared_write = parent.st_mode & 0o022 != 0;
    if parent.st_uid != 0 || shared_write {
        return Ok(None);
    }
    let link = rustix::fs::statat(directory, name, AtFlags::SYMLINK_NOFOLLOW).map_err(io_error)?;
    if FileType::from_raw_mode(link.st_mode) != FileType::Symlink || link.st_uid != 0 {
        return Ok(None);
    }
    let target = rustix::fs::readlinkat(directory, name, Vec::new()).map_err(io_error)?;
    Ok(Some(PathBuf::from(
        <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(target.into_bytes()),
    )))
}

fn anchored_parent(path: &Path, create: bool) -> io::Result<(OwnedFd, &std::ffi::OsStr)> {
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "private storage path must name a file",
        )
    })?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    Ok((open_directory(parent, create)?, name))
}

/// Create a directory without following symlinked components and restrict its
/// final opened directory to the current user.
pub fn ensure_private_dir(path: &Path) -> io::Result<()> {
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    let directory = open_directory(path, true)?;
    fchmod(&directory, PRIVATE_DIR_MODE).map_err(io_error)
}

/// Process-owned private staging directory removed recursively on drop.
#[derive(Debug)]
pub struct PrivateTempDir {
    path: PathBuf,
}

impl PrivateTempDir {
    /// Create a cryptographically unpredictable directory below an anchored
    /// symlink-safe `base` directory.
    pub fn create_in(base: &Path, prefix: &str) -> io::Result<Self> {
        let base_fd = open_directory(base, true)?;
        let safe_prefix: String = prefix
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '-' {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        for _ in 0..16 {
            let name = format!("{safe_prefix}-{}", random_suffix()?);
            match mkdirat(&base_fd, name.as_str(), PRIVATE_DIR_MODE) {
                Ok(()) => {
                    return Ok(Self {
                        path: base.join(name),
                    });
                }
                Err(error) if error == rustix::io::Errno::EXIST => continue,
                Err(error) => return Err(io_error(error)),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique private staging directory",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Remove the empty `<prefix>-<pid>-…` folders in `base` that ended runs
/// left behind; see [`crate::controllers::staging_sweep`]. Best effort:
/// anything that cannot be read or removed is left alone. `rmdir` is what
/// keeps a folder with files in it, and refuses a symlink.
pub fn sweep_stale_private_dirs(base: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    let running = |pid: u32| Path::new("/proc").join(pid.to_string()).exists();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if crate::controllers::staging_sweep::is_stale(name, prefix, std::process::id(), running) {
            let _ = fs::remove_dir(entry.path());
        }
    }
}

impl Drop for PrivateTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Verify that a downloaded staging path is a regular file without following
/// any symlinked component, then make it private through the opened handle.
pub fn restrict_private_file(path: &Path) -> io::Result<()> {
    let (parent, name) = anchored_parent(path, false)?;
    let file = openat(
        &parent,
        name,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io_error)?;
    let metadata = fstat(&file).map_err(io_error)?;
    if !FileType::from_raw_mode(metadata.st_mode).is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "private staging path must be a regular file",
        ));
    }
    fchmod(&file, PRIVATE_FILE_MODE).map_err(io_error)
}

/// Open a user-private appendable file without following any symlinked path
/// component. Existing permissive modes are repaired through the open handle.
pub fn open_private_append(path: &Path) -> io::Result<fs::File> {
    let (parent, name) = anchored_parent(path, true)?;
    let file = openat(
        &parent,
        name,
        OFlags::RDWR | OFlags::APPEND | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        PRIVATE_FILE_MODE,
    )
    .map_err(io_error)?;
    fchmod(&file, PRIVATE_FILE_MODE).map_err(io_error)?;
    Ok(fs::File::from(file))
}

/// Atomically replace `path` with a user-private file produced by `write`.
/// The previous file remains intact on every failure before rename. A failure
/// syncing the parent after rename means replacement committed but durability
/// could not be confirmed.
pub fn replace_private_atomic_with<F>(path: &Path, write: F) -> io::Result<()>
where
    F: FnOnce(&mut fs::File) -> io::Result<()>,
{
    let (parent, destination) = anchored_parent(path, true)?;
    let display_name = destination.to_string_lossy();
    let mut created = None;
    for _ in 0..16 {
        let temp = format!(".{display_name}.{}.tmp", random_suffix()?);
        match openat(
            &parent,
            temp.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            PRIVATE_FILE_MODE,
        ) {
            Ok(file) => {
                created = Some((temp, fs::File::from(file)));
                break;
            }
            Err(error) if error == rustix::io::Errno::EXIST => continue,
            Err(error) => return Err(io_error(error)),
        }
    }
    let Some((temp, mut file)) = created else {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique atomic sibling",
        ));
    };

    let result = (|| {
        write(&mut file)?;
        file.sync_all()?;
        renameat(&parent, temp.as_str(), &parent, destination).map_err(io_error)?;
        fsync(&parent).map_err(io_error)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = unlinkat(&parent, temp.as_str(), AtFlags::empty());
    }
    result
}

/// Atomically replace `path` with user-private in-memory contents. A final
/// destination symlink is replaced, while symlinked ancestors are rejected.
pub fn write_private_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace_private_atomic_with(path, |file| file.write_all(contents))
}
