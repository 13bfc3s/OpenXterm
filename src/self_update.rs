//! Finding out how this OpenXterm was installed, and running the commands
//! that update it. The decisions are [`crate::updater`]'s; this is the part
//! that touches the filesystem and spawns git and cargo, shared by the
//! window's updater and `openxterm --update`.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::updater::{
    cargo_compiling_crate, cargo_install_argv, cargo_install_root, detect_install_kind,
    find_checkout_root, ls_remote_argv, parse_ls_remote, read_cargo_install, CargoInstall,
    InstallKind,
};

/// How the running binary was installed.
#[derive(Clone, Debug)]
pub struct Installation {
    pub kind: InstallKind,
    /// The git checkout it was built in, for [`InstallKind::SourceCheckout`].
    pub checkout: Option<PathBuf>,
    /// Cargo's record of installing it, for [`InstallKind::CargoInstall`].
    pub cargo: Option<CargoInstall>,
    /// The release installer's record, for [`InstallKind::ReleaseInstall`].
    pub release: Option<crate::controllers::release_install::ReleaseInstall>,
}

/// Classify the running binary.
pub fn detect() -> Installation {
    let exe = std::env::current_exe()
        .and_then(|exe| exe.canonicalize())
        .unwrap_or_default();
    let checkout = find_checkout_root(&exe).or_else(|| {
        // A `cargo run` binary sits under target/, but a packaged one does
        // not; fall back to the working directory so a developer launching
        // from the checkout is still recognized.
        std::env::current_dir()
            .ok()
            .and_then(|dir| find_checkout_root(&dir))
    });
    let cargo = cargo_install_root(&exe).and_then(|root| {
        let record = std::fs::read_to_string(root.join(".crates2.json")).ok()?;
        read_cargo_install(&record, &root)
    });
    let release = crate::controllers::release_install::manifest_path(&exe).and_then(|path| {
        let text = std::fs::read_to_string(&path).ok()?;
        // share/openxterm/install-manifest, three levels below the prefix.
        let prefix = path.parent()?.parent()?.parent()?;
        crate::controllers::release_install::parse_manifest(&text, prefix)
    });
    let kind = crate::updater::with_appimage(
        crate::controllers::release_install::classify(
            detect_install_kind(&exe, checkout.as_deref(), cargo.is_some()),
            release.as_ref(),
        ),
        std::env::var_os("APPIMAGE").is_some(),
    );
    Installation {
        kind,
        checkout,
        cargo,
        release,
    }
}

/// Run the release installer that updates `release`, checking only (`check`)
/// or installing. Its output goes straight to this process's, and its exit
/// status is returned: 0 done or current, 10 an update exists (check), else
/// failed with the installation left as it was.
pub fn run_release_installer(
    release: &crate::controllers::release_install::ReleaseInstall,
    check: bool,
) -> Result<i32, String> {
    let installer = crate::controllers::release_install::installer_path(release);
    if !installer.is_file() {
        return Err(format!(
            "the installer that updates this installation is missing ({}); \
             reinstall with the release's install.sh",
            installer.display()
        ));
    }
    let argv = crate::launchers::release_installer_argv(&installer, &release.prefix, check);
    let status = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .status()
        .map_err(|error| format!("bash: {error}"))?;
    Ok(status.code().unwrap_or(1))
}

/// The commit `install`'s branch is at now, asked of its repository.
pub fn latest_commit(install: &CargoInstall) -> Result<String, String> {
    let argv = ls_remote_argv(install);
    let output = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        // Never stop to ask for a username: a private repository needs
        // credentials git already has (a credential helper or SSH key).
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|error| format!("git: {error} (is git installed?)"))?;
    if !output.status.success() {
        return Err(format!(
            "could not reach {}: {}",
            install.git_url,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    parse_ls_remote(&String::from_utf8_lossy(&output.stdout)).ok_or_else(|| {
        format!(
            "{} has no branch {}",
            install.git_url,
            install.branch.as_deref().unwrap_or("HEAD")
        )
    })
}

/// How many packages the build installs, for progress: cargo announces no
/// total when its output is piped. The lockfile this binary was built from
/// is the closest estimate of the next build's.
pub fn expected_crates() -> usize {
    crate::updater::lockfile_package_count(include_str!("../Cargo.lock"))
}

/// Run `cargo install` for `install` again, handing each output line to
/// `line` and each newly compiled crate's name to `compiled`.
pub fn reinstall(
    install: &CargoInstall,
    mut line: impl FnMut(&str),
    mut compiled: impl FnMut(&str),
) -> Result<(), String> {
    let argv = cargo_install_argv(install);
    line(&format!("$ {}", argv.join(" ")));
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .env("GIT_TERMINAL_PROMPT", "0")
        // Fetch with the git command, as the check did, rather than cargo's
        // built-in git library. They read credentials differently (a `gh`
        // or other `!command` credential helper, an SSH agent), so without
        // this a check that reached a private repository could be followed
        // by an install that cannot.
        .env("CARGO_NET_GIT_FETCH_WITH_CLI", "true")
        .spawn()
        .map_err(|error| format!("cargo: {error} (is the Rust toolchain installed?)"))?;
    // Cargo reports progress on stderr, not stdout.
    if let Some(stderr) = child.stderr.take() {
        for text in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(name) = cargo_compiling_crate(&text) {
                compiled(name);
            }
            line(&text);
        }
    }
    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("cargo install failed; see its output".to_string()),
        Err(error) => Err(format!("cargo: {error}")),
    }
}

/// The binary an update installed, to restart into.
pub fn installed_binary(install: &CargoInstall) -> PathBuf {
    install.root.join("bin").join("openxterm")
}
