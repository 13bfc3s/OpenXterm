//! The Remote files pane's connection, whichever protocol the session uses.
//!
//! The pane and the transfer queue list folders, resolve the login directory
//! and run [`FileOperationPlan`]s; this is the one place that says how, over
//! SFTP (an `sftp` process per batch, as before) or FTP/FTPS (in process,
//! [`crate::ftp`]). The connection a job carries is the one it was built
//! with, so an operation can never run as a different identity than the one
//! the pane showed when it was asked for.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::credentials::CredentialSecret;
use crate::file_browser::SftpListingProvider;
use crate::ftp::{connect, CertificateProblem, FtpFailure, FtpPlan, FtpSession};
use crate::sftp::{
    BatchOutcome, ConflictPolicy, FileOperationPlan, OpenSshSftpBatchRunner,
    OpenSshSftpListingProvider, RemoteEntry, RemoteEntryKind, RemotePath, SftpConnectionPlan,
};

/// How a session's files are reached, with what is needed to log in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteConnection {
    Sftp(SftpConnectionPlan),
    /// FTP or FTPS. The password is held only in memory; its `Debug` is
    /// redacted.
    Ftp(FtpPlan, CredentialSecret),
}

/// Progress from a running operation: an `sftp` process to sample, or bytes
/// moved so far by the in-process FTP client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Process(u32),
    Bytes(u64),
}

/// Why a listing failed, with what the pane can act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteError {
    pub message: String,
    /// An FTPS certificate was refused: the user can be offered to trust it.
    pub certificate: Option<CertificateProblem>,
    /// The FTP login was refused: the saved password is wrong.
    pub login_refused: bool,
}

impl RemoteError {
    fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            certificate: None,
            login_refused: false,
        }
    }
}

impl From<FtpFailure> for RemoteError {
    fn from(failure: FtpFailure) -> Self {
        Self {
            message: failure.to_string(),
            login_refused: matches!(failure, FtpFailure::Login(_)),
            certificate: match failure {
                FtpFailure::Certificate(problem) => Some(problem),
                _ => None,
            },
        }
    }
}

impl std::fmt::Display for RemoteError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

fn io_error(error: io::Error) -> RemoteError {
    RemoteError::plain(error.to_string())
}

fn ftp_io(failure: FtpFailure) -> io::Error {
    io::Error::other(failure.to_string())
}

impl RemoteConnection {
    fn ftp_session(&self) -> Option<Result<FtpSession, FtpFailure>> {
        match self {
            Self::Ftp(plan, password) => Some(connect(plan, password)),
            Self::Sftp(_) => None,
        }
    }

    /// The entries of `directory`, or `None` when cancelled.
    pub fn list_dir_cancellable(
        &self,
        directory: &RemotePath,
        cancel: &AtomicBool,
    ) -> Result<Option<Vec<RemoteEntry>>, RemoteError> {
        match self {
            Self::Sftp(plan) => OpenSshSftpListingProvider::new(plan.clone())
                .list_dir_cancellable(directory, cancel)
                .map_err(io_error),
            Self::Ftp(..) => {
                let mut session = self.ftp_session().expect("ftp")?;
                let entries = session.list(directory)?;
                session.quit();
                Ok((!cancelled(cancel)).then_some(entries))
            }
        }
    }

    /// The login directory and its entries, or `None` when cancelled.
    pub fn home_listing_cancellable(
        &self,
        cancel: &AtomicBool,
    ) -> Result<Option<(RemotePath, Vec<RemoteEntry>)>, RemoteError> {
        match self {
            Self::Sftp(plan) => OpenSshSftpListingProvider::new(plan.clone())
                .home_listing_cancellable(cancel)
                .map_err(io_error),
            Self::Ftp(..) => {
                let mut session = self.ftp_session().expect("ftp")?;
                let home = session.home()?;
                let entries = session.list(&home)?;
                session.quit();
                Ok((!cancelled(cancel)).then_some((home, entries)))
            }
        }
    }

    /// The login directory, or `None` when cancelled.
    pub fn resolve_home_cancellable(
        &self,
        cancel: &AtomicBool,
    ) -> Result<Option<RemotePath>, RemoteError> {
        match self {
            Self::Sftp(plan) => OpenSshSftpListingProvider::new(plan.clone())
                .resolve_home_dir_cancellable(cancel)
                .map_err(io_error),
            Self::Ftp(..) => {
                let mut session = self.ftp_session().expect("ftp")?;
                let home = session.home()?;
                session.quit();
                Ok((!cancelled(cancel)).then_some(home))
            }
        }
    }

    /// A listing for planning a tree walk (recursive delete or copy).
    pub fn list_dir(&self, directory: &RemotePath) -> io::Result<Vec<RemoteEntry>> {
        match self {
            Self::Sftp(plan) => OpenSshSftpListingProvider::new(plan.clone()).list_dir(directory),
            Self::Ftp(..) => {
                let mut session = self.ftp_session().expect("ftp").map_err(ftp_io)?;
                let entries = session.list(directory).map_err(ftp_io)?;
                session.quit();
                Ok(entries)
            }
        }
    }

    /// Run `operation`, polling `cancel`, reporting progress through `tick`.
    pub fn execute_cancellable(
        &self,
        operation: &FileOperationPlan,
        cancel: &AtomicBool,
        mut tick: impl FnMut(Tick),
    ) -> io::Result<BatchOutcome> {
        match self {
            Self::Sftp(plan) => {
                let batch = operation
                    .to_sftp_batch_command()
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
                OpenSshSftpBatchRunner.run_batch_cancellable_with_progress(
                    plan,
                    &batch,
                    cancel,
                    |pid| tick(Tick::Process(pid)),
                )
            }
            Self::Ftp(..) => {
                let mut session = self.ftp_session().expect("ftp").map_err(ftp_io)?;
                let result = ftp_execute(&mut session, operation, cancel, &mut |bytes| {
                    tick(Tick::Bytes(bytes))
                });
                match result {
                    Ok(()) => {
                        session.quit();
                        Ok(BatchOutcome::Completed(String::new()))
                    }
                    Err(FtpFailure::Cancelled) => Ok(BatchOutcome::Cancelled),
                    Err(failure) => Err(ftp_io(failure)),
                }
            }
        }
    }
}

fn cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(std::sync::atomic::Ordering::Acquire)
}

fn remote_child(directory: &RemotePath, name: &str) -> Result<RemotePath, FtpFailure> {
    let joined = if directory.as_str().ends_with('/') {
        format!("{}{name}", directory.as_str())
    } else {
        format!("{}/{name}", directory.as_str())
    };
    RemotePath::new(&joined).map_err(|_| FtpFailure::Local(format!("bad remote name '{name}'")))
}

/// Whether `path` exists on the server, by listing its parent.
fn remote_exists(session: &mut FtpSession, path: &RemotePath) -> Result<bool, FtpFailure> {
    let parent = match path.as_str().rsplit_once('/') {
        Some(("", _)) | None => RemotePath::new("/").expect("root"),
        Some((parent, _)) => RemotePath::new(parent)
            .map_err(|_| FtpFailure::Local(format!("bad remote path {}", path.as_str())))?,
    };
    Ok(session
        .list(&parent)?
        .iter()
        .any(|entry| entry.path == *path))
}

/// FTP has no resume of its own here and no server-side "fail if exists":
/// `FailIfExists` is checked by listing first, and `Resume` transfers whole.
fn refuse_existing(
    session: &mut FtpSession,
    policy: ConflictPolicy,
    remote: &RemotePath,
) -> Result<(), FtpFailure> {
    if policy == ConflictPolicy::FailIfExists && remote_exists(session, remote)? {
        return Err(FtpFailure::Server(format!(
            "{} already exists",
            remote.as_str()
        )));
    }
    Ok(())
}

/// Run one plan over an open FTP session. `bytes` counts across the whole
/// plan, so a folder's progress keeps rising rather than restarting per file.
pub fn ftp_execute(
    session: &mut FtpSession,
    operation: &FileOperationPlan,
    cancel: &AtomicBool,
    bytes: &mut dyn FnMut(u64),
) -> Result<(), FtpFailure> {
    let mut done = 0u64;
    match operation {
        FileOperationPlan::Upload {
            local_path,
            remote_path,
            conflict_policy,
            recursive,
        } => {
            let local = Path::new(local_path);
            if *recursive && local.is_dir() {
                upload_tree(session, local, remote_path, cancel, &mut done, bytes)
            } else {
                refuse_existing(session, *conflict_policy, remote_path)?;
                session.upload(local, remote_path, cancel, &mut *bytes)
            }
        }
        FileOperationPlan::Download {
            remote_path,
            local_path,
            conflict_policy,
            recursive,
        } => {
            let local = PathBuf::from(local_path);
            if *conflict_policy == ConflictPolicy::FailIfExists && local.exists() {
                return Err(FtpFailure::Local(format!("{local_path} already exists")));
            }
            if *recursive {
                download_tree(session, remote_path, &local, cancel, &mut done, bytes)
            } else {
                session.download(remote_path, &local, cancel, &mut *bytes)
            }
        }
        FileOperationPlan::Delete {
            remote_path,
            directory,
        } => {
            if *directory {
                session.remove_dir(remote_path)
            } else {
                session.remove_file(remote_path)
            }
        }
        FileOperationPlan::DeleteTree {
            files, directories, ..
        } => {
            for file in files {
                check(cancel)?;
                session.remove_file(file)?;
            }
            for directory in directories {
                check(cancel)?;
                session.remove_dir(directory)?;
            }
            Ok(())
        }
        FileOperationPlan::Rename {
            from,
            to,
            conflict_policy,
        } => {
            refuse_existing(session, *conflict_policy, to)?;
            session.rename(from, to)
        }
        FileOperationPlan::Mkdir { remote_path } => session.mkdir(remote_path),
        // FTP has no copy on the server, so the bytes make a round trip
        // through a private temporary file here.
        FileOperationPlan::Copy { from, to } => copy_via_local(session, from, to, cancel, bytes),
        FileOperationPlan::CopyTree {
            directories, files, ..
        } => {
            for directory in directories {
                check(cancel)?;
                session.mkdir(directory)?;
            }
            for (from, to) in files {
                check(cancel)?;
                copy_via_local(session, from, to, cancel, bytes)?;
            }
            Ok(())
        }
    }
}

fn check(cancel: &AtomicBool) -> Result<(), FtpFailure> {
    if cancelled(cancel) {
        Err(FtpFailure::Cancelled)
    } else {
        Ok(())
    }
}

fn upload_tree(
    session: &mut FtpSession,
    local: &Path,
    remote: &RemotePath,
    cancel: &AtomicBool,
    done: &mut u64,
    bytes: &mut dyn FnMut(u64),
) -> Result<(), FtpFailure> {
    check(cancel)?;
    // An existing folder is merged into, as `put -r` does.
    let _ = session.mkdir(remote);
    let mut children: Vec<_> = std::fs::read_dir(local)
        .map_err(|error| FtpFailure::Local(format!("{}: {error}", local.display())))?
        .filter_map(Result::ok)
        .collect();
    children.sort_by_key(|entry| entry.file_name());
    for child in children {
        let name = child.file_name().to_string_lossy().into_owned();
        let target = remote_child(remote, &name)?;
        // Not followed: a link in the tree could point anywhere on this
        // machine, and uploading it would send whatever that is.
        let kind = child
            .file_type()
            .map_err(|error| FtpFailure::Local(error.to_string()))?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            upload_tree(session, &child.path(), &target, cancel, done, bytes)?;
        } else if kind.is_file() {
            let base = *done;
            let mut last = 0;
            session.upload(&child.path(), &target, cancel, |n| {
                last = n;
                bytes(base + n)
            })?;
            *done = base + last;
        }
    }
    Ok(())
}

fn download_tree(
    session: &mut FtpSession,
    remote: &RemotePath,
    local: &Path,
    cancel: &AtomicBool,
    done: &mut u64,
    bytes: &mut dyn FnMut(u64),
) -> Result<(), FtpFailure> {
    check(cancel)?;
    std::fs::create_dir_all(local)
        .map_err(|error| FtpFailure::Local(format!("{}: {error}", local.display())))?;
    for entry in session.list(remote)? {
        // Names were checked when listed; the local path is built from the
        // last component only, so it stays under `local`.
        let name = entry.path.file_name().to_string();
        let target = local.join(&name);
        match entry.kind {
            RemoteEntryKind::Directory => {
                download_tree(session, &entry.path, &target, cancel, done, bytes)?
            }
            RemoteEntryKind::File => {
                let base = *done;
                let mut last = 0;
                session.download(&entry.path, &target, cancel, |n| {
                    last = n;
                    bytes(base + n)
                })?;
                *done = base + last;
            }
            // A link on the server is not followed into a tree download.
            RemoteEntryKind::Symlink => {}
        }
    }
    Ok(())
}

fn copy_via_local(
    session: &mut FtpSession,
    from: &RemotePath,
    to: &RemotePath,
    cancel: &AtomicBool,
    bytes: &mut dyn FnMut(u64),
) -> Result<(), FtpFailure> {
    let scratch = crate::secure_storage::PrivateTempDir::create_in(
        &std::env::temp_dir(),
        "openxterm-ftp-copy",
    )
    .map_err(|error| FtpFailure::Local(format!("temporary folder: {error}")))?;
    let local = scratch.path().join("copy");
    session.download(from, &local, cancel, |n| bytes(n / 2))?;
    let size = std::fs::metadata(&local)
        .map(|meta| meta.len())
        .unwrap_or(0);
    session.upload(&local, to, cancel, |n| bytes(size / 2 + n / 2))
}
