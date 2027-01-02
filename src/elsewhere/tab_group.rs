//! A group of its own for every terminal: a matter of systemd, so nothing is
//! done here. Every program starts as it is.

use std::ffi::OsString;
use std::io;

pub fn enable() {}

pub fn launch_argv(argv: &[String]) -> Vec<String> {
    argv.to_vec()
}

pub fn requested_command(_args: &[OsString]) -> Option<&[OsString]> {
    None
}

pub fn run(_command: &[OsString]) -> io::Error {
    io::ErrorKind::Unsupported.into()
}

pub fn join_own_group() -> bool {
    false
}
