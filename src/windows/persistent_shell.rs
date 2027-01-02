//! Shells that outlive the window: not on Windows yet. They need a process that
//! keeps a pseudoconsole and serves it over a named pipe.

use std::io::{self, Write};
use std::net::TcpStream;
use std::path::Path;

use crate::controllers::terminal_workspace::RunningShell;
use crate::credentials::CredentialStore;
use crate::diagnostics::{AppError, ErrorKind};
use crate::recovery::RecoveryKey;

pub const SUPPORTED: bool = false;
pub const KEY_ON_STDIN: &str = "--key-on-stdin";

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "persistent shells are not available on Windows yet",
    )
}

pub fn running() -> Vec<RunningShell> {
    Vec::new()
}

pub fn is_running(_id: u64) -> bool {
    false
}

pub fn seal_leftovers(_key: &RecoveryKey) -> io::Result<usize> {
    Ok(0)
}

pub fn recovery_key(_store: &mut impl CredentialStore) -> Result<RecoveryKey, AppError> {
    Err(AppError::new(ErrorKind::Storage, unsupported().to_string()))
}

pub fn serve(_: u64, _: String, _: &Path, _: Option<RecoveryKey>) -> io::Result<()> {
    Err(unsupported())
}

/// There is never one.
pub(crate) struct Client {
    pub id: u64,
    pub socket: TcpStream,
}

impl Client {
    pub fn connect(
        _saved: Option<u64>,
        _shell: &str,
        _cwd: Option<&Path>,
        _key: Option<&RecoveryKey>,
    ) -> io::Result<Self> {
        Err(unsupported())
    }

    pub fn resize(&mut self, _cols: u16, _rows: u16) -> io::Result<()> {
        Err(unsupported())
    }

    pub fn clear(&mut self) {}

    pub fn close(&mut self) {}
}

impl Write for Client {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(unsupported())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
