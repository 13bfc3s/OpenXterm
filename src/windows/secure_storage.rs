//! Private, atomic application state on Windows.
//!
//! There are no modes to set. What keeps other users out is the folder: files
//! made under `%APPDATA%`, `%LOCALAPPDATA%` and `%TEMP%` inherit an access list
//! with only this user, SYSTEM and the administrators on it. A settings folder
//! put elsewhere with `OPENXTERM_CONFIG_DIR` is as private as its parent.
//!
//! A link is refused where it is the file or folder itself. Links further up
//! are followed: a profile moved to another disk is reached through one.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ring::rand::{SecureRandom, SystemRandom};

fn random_suffix() -> io::Result<String> {
    let mut nonce = [0u8; 16];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| io::Error::other("no random numbers"))?;
    Ok(nonce.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Junctions count as links here, as they do for [`fs::FileType`].
fn refuse_link(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "private storage path is a link",
        )),
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn make_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) => ensure_private_dir(parent),
        None => Ok(()),
    }
}

pub fn ensure_private_dir(path: &Path) -> io::Result<()> {
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    refuse_link(path)?;
    fs::create_dir_all(path)
}

/// Process-owned private staging directory removed recursively on drop.
#[derive(Debug)]
pub struct PrivateTempDir {
    path: PathBuf,
}

impl PrivateTempDir {
    /// Create a directory with an unpredictable name in `base`.
    pub fn create_in(base: &Path, prefix: &str) -> io::Result<Self> {
        ensure_private_dir(base)?;
        let prefix: String = prefix
            .chars()
            .map(|ch| match ch {
                'a'..='z' | 'A'..='Z' | '0'..='9' | '-' => ch,
                _ => '_',
            })
            .collect();
        let path = base.join(format!("{prefix}-{}", random_suffix()?));
        fs::create_dir(&path)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PrivateTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Empty folders an ended run left behind stay until Windows clears `%TEMP%`:
/// which of them belong to a running OpenXterm is not known here yet.
pub fn sweep_stale_private_dirs(_base: &Path, _prefix: &str) {}

/// Verify that a downloaded staging path is a regular file.
pub fn restrict_private_file(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_file() {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "private staging path must be a regular file",
    ))
}

pub fn open_private_append(path: &Path) -> io::Result<fs::File> {
    make_parent(path)?;
    refuse_link(path)?;
    fs::File::options()
        .read(true)
        .append(true)
        .create(true)
        .open(path)
}

/// Atomically replace `path` with the file `write` produces. The previous file
/// remains intact on every failure.
pub fn replace_private_atomic_with<F>(path: &Path, write: F) -> io::Result<()>
where
    F: FnOnce(&mut fs::File) -> io::Result<()>,
{
    make_parent(path)?;
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "private storage path must name a file",
        )
    })?;
    let temp = path.with_file_name(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        random_suffix()?
    ));
    let mut file = fs::File::create_new(&temp)?;
    let written = write(&mut file).and_then(|()| file.sync_all());
    // Windows does not rename a file that is open.
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

pub fn write_private_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace_private_atomic_with(path, |file| file.write_all(contents))
}
