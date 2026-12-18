//! An OpenXterm installed from a release by `packaging/install.sh`.
//!
//! The installer writes `PREFIX/share/openxterm/install-manifest` beside the
//! binary it puts in `PREFIX/bin`, and keeps its own copy, the one that came
//! out of the verified tarball, at `PREFIX/share/openxterm/install.sh`. Such an
//! installation updates by running that copy again: never a script fetched
//! fresh, and never by OpenXterm downloading and replacing itself.
//!
//! Pure: the caller reads the manifest and runs the installer.

use std::path::{Path, PathBuf};

use crate::updater::InstallKind;

/// What the installer recorded about the release it installed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseInstall {
    /// The prefix holding `bin/openxterm` and `share/openxterm/`.
    pub prefix: PathBuf,
    /// `0.2.0`, without the `v`.
    pub version: String,
    /// What the installer could verify ("checksum verified", or checksum
    /// and signature), so the app never claims more than it did.
    pub verified: String,
}

/// The manifest an installer would have written for `exe`, if `exe` is
/// `PREFIX/bin/openxterm`.
pub fn manifest_path(exe: &Path) -> Option<PathBuf> {
    let prefix = install_prefix(exe)?;
    Some(prefix.join("share/openxterm/install-manifest"))
}

fn install_prefix(exe: &Path) -> Option<&Path> {
    let bin = exe.parent()?;
    if bin.file_name()? != "bin" {
        return None;
    }
    bin.parent()
}

/// Read a manifest. `None` unless it names a version, so a stray or
/// half-written file is never taken for an installation.
pub fn parse_manifest(text: &str, prefix: &Path) -> Option<ReleaseInstall> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    let version = value("version")?;
    let plausible = version
        .split(['.', '-'])
        .next()
        .is_some_and(|major| !major.is_empty() && major.bytes().all(|b| b.is_ascii_digit()));
    if !plausible {
        return None;
    }
    Some(ReleaseInstall {
        prefix: prefix.to_path_buf(),
        version: version.to_string(),
        verified: value("verified").unwrap_or("checksum verified").to_string(),
    })
}

/// The installer copy that updates `install`.
pub fn installer_path(install: &ReleaseInstall) -> PathBuf {
    install.prefix.join("share/openxterm/install.sh")
}

/// How this binary updates, given what [`crate::updater::detect_install_kind`]
/// decided from its path and whether a release manifest sits beside it.
///
/// A package manager's path still wins: a manifest there was not written by
/// a per-user install and must not make dpkg's file ours to replace.
/// Otherwise the manifest wins, because it describes this very binary: over a
/// loose binary, over a cargo record (the installer wrote the binary after
/// cargo did), and over a checkout, which detection also finds from the
/// working directory, so a release install run from inside someone's clone
/// would otherwise try to update the clone.
pub fn classify(kind: InstallKind, release: Option<&ReleaseInstall>) -> InstallKind {
    match (kind, release) {
        (InstallKind::SystemPackage, _) => InstallKind::SystemPackage,
        (_, Some(_)) => InstallKind::ReleaseInstall,
        (kind, None) => kind,
    }
}
