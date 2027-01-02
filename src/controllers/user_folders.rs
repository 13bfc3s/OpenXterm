//! Where a user's files go on each system.
//!
//! Takes the environment as a function, so that every system's answer can be
//! tested on any of them.

use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Linux,
    MacOs,
    Windows,
}

impl System {
    pub const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Linux
    };
}

fn folder(name: &str, variable: &impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    variable(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn home(system: System, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    match system {
        System::Linux | System::MacOs => folder("HOME", &variable),
        System::Windows => folder("USERPROFILE", &variable),
    }
}

/// The folder for settings, saved sessions and the tab layout.
pub fn config(system: System, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    match system {
        System::Linux => folder("XDG_CONFIG_HOME", &variable)
            .or_else(|| Some(folder("HOME", &variable)?.join(".config")))
            .map(|config| config.join("openxterm")),
        System::MacOs => Some(
            folder("HOME", &variable)?
                .join("Library")
                .join("Application Support")
                .join("OpenXterm"),
        ),
        System::Windows => Some(folder("APPDATA", &variable)?.join("OpenXterm")),
    }
}

/// The folder for the diagnostic log: what may be lost, but not at once.
pub fn state(system: System, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    match system {
        System::Linux => folder("XDG_STATE_HOME", &variable)
            .or_else(|| Some(folder("HOME", &variable)?.join(".local").join("state")))
            .map(|state| state.join("openxterm")),
        System::MacOs => Some(
            folder("HOME", &variable)?
                .join("Library")
                .join("Logs")
                .join("OpenXterm"),
        ),
        // Not `APPDATA`, which a company network copies between computers.
        System::Windows => Some(folder("LOCALAPPDATA", &variable)?.join("OpenXterm")),
    }
}
