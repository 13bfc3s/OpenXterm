//! Self-update from the source the binary was built from.
//!
//! The updater does not download release artifacts. A tagged release publishes
//! a tarball and a deb, but nothing here fetches either; what it works from is
//! the source the binary was built from, so "check for updates" means one of:
//!
//! - **A git checkout**: is it behind its upstream branch? If so,
//!   fast-forward it, rebuild, and re-exec.
//! - **A `cargo install --git` install**: has the branch it was installed
//!   from moved past the commit cargo recorded? If so, run the same
//!   `cargo install` again. Cargo builds from the repository it names, with
//!   the locked dependency graph, so an update is exactly as trustworthy as
//!   the first install.
//!
//! That only makes sense for source builds. A binary installed by the system
//! package manager is owned by dpkg/rpm - replacing it behind the package
//! manager's back corrupts its database - so for those OpenXterm reports the
//! situation and stops. [`InstallKind`] draws that line.
//!
//! Everything that parses command output or decides what is allowed is a pure
//! function here, so the policy is testable without running git or cargo.

use std::path::Path;

/// How this OpenXterm was installed, which decides how it may update itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InstallKind {
    /// Running out of a git checkout that still has its Cargo manifest: it can
    /// pull and rebuild in place.
    SourceCheckout,
    /// Installed under a system prefix by a package manager, which owns the
    /// file. OpenXterm must not overwrite it.
    SystemPackage,
    /// Installed by `cargo install --git`, which recorded the repository,
    /// branch and commit ([`CargoInstall`]): it updates by installing again.
    CargoInstall,
    /// A standalone binary somewhere else - a tarball unpacked by hand.
    /// Replaceable from a release tarball, but by hand: nothing here
    /// downloads one.
    Standalone,
    /// Installed from a release by `packaging/install.sh`, which recorded it
    /// ([`crate::controllers::release_install`]): it updates by running the
    /// installer copy that came out of the verified tarball.
    ReleaseInstall,
    /// Running from an AppImage, whose runtime mounts it read-only and sets
    /// `APPIMAGE` to the file. It updates by downloading the next AppImage;
    /// nothing here rewrites the file it is running from.
    AppImage,
}

impl InstallKind {
    /// Whether OpenXterm may update itself in this installation.
    pub const fn can_self_update(self) -> bool {
        matches!(self, Self::SourceCheckout | Self::CargoInstall)
    }

    /// What to tell the user when it cannot.
    pub const fn advice(self) -> &'static str {
        match self {
            Self::SourceCheckout => "This checkout can be updated in place.",
            Self::CargoInstall => {
                "Installed with cargo install from git: updating builds the newest commit \
                 of the same branch and installs it over this one."
            }
            Self::SystemPackage => {
                "OpenXterm was installed by your package manager, which owns this binary. \
                 Update it with your package manager, or install the new release's .deb or .rpm \
                 (for example `sudo apt install ./openxterm_<version>_amd64.deb` or \
                 `sudo dnf install ./openxterm-<version>-1.x86_64.rpm`)."
            }
            Self::Standalone => {
                "OpenXterm is running as a standalone binary rather than a checkout, so it \
                 cannot rebuild itself. Install the current release with its install.sh \
                 (it verifies the download and can update itself afterwards), or run \
                 OpenXterm from a git checkout to update from source."
            }
            Self::ReleaseInstall => {
                "Installed from a release. A newer release is downloaded and checked against \
                 the OpenXterm release key before anything is replaced; `openxterm --update` \
                 does the same from a terminal."
            }
            Self::AppImage => {
                "Running from an AppImage. Download the new release's \
                 OpenXterm-<version>-x86_64.AppImage from the releases page and replace this \
                 file with it; its SHA256SUMS is signed by the OpenXterm release key."
            }
        }
    }
}

/// System prefixes a package manager installs into. A binary under one of these
/// is not ours to replace.
const SYSTEM_PREFIXES: &[&str] = &["/usr/", "/bin/", "/sbin/", "/opt/", "/snap/", "/nix/store/"];

/// Classify an installation from the running executable's path, whether a
/// git checkout with a Cargo manifest sits above it, and whether cargo
/// recorded installing it from git ([`read_cargo_install`]).
///
/// Pure so the policy is testable: the caller does the filesystem probing.
pub fn detect_install_kind(
    exe: &Path,
    checkout_root: Option<&Path>,
    cargo_installed: bool,
) -> InstallKind {
    let path = exe.to_string_lossy();
    // A system-managed path wins even if a checkout happens to be nearby, so a
    // developer with a checkout cannot accidentally have OpenXterm overwrite
    // the packaged copy.
    if SYSTEM_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
    {
        return InstallKind::SystemPackage;
    }
    match (checkout_root, cargo_installed) {
        (Some(_), _) => InstallKind::SourceCheckout,
        (None, true) => InstallKind::CargoInstall,
        (None, false) => InstallKind::Standalone,
    }
}

/// The installation kind once the AppImage runtime is accounted for:
/// `appimage` is whether `APPIMAGE` is set. An AppImage wins over whatever the
/// mounted path looks like, since that mount vanishes when the app exits.
pub const fn with_appimage(kind: InstallKind, appimage: bool) -> InstallKind {
    if appimage {
        InstallKind::AppImage
    } else {
        kind
    }
}

/// Where and from what `cargo install --git` installed this binary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CargoInstall {
    /// The `--root` it was installed under: the binary is `<root>/bin/openxterm`.
    pub root: std::path::PathBuf,
    /// The repository, as given to `--git`.
    pub git_url: String,
    /// The branch, as given to `--branch`; `None` for the default branch.
    pub branch: Option<String>,
    /// The commit it was built from.
    pub rev: String,
}

impl CargoInstall {
    /// The first characters of a commit id, as git shows them.
    pub fn short(rev: &str) -> &str {
        &rev[..rev.len().min(9)]
    }
}

/// The install root for a binary at `exe`, when it sits in a `bin` directory
/// the way `cargo install --root` puts it.
pub fn cargo_install_root(exe: &Path) -> Option<std::path::PathBuf> {
    let bin = exe.parent()?;
    (bin.file_name()? == "bin").then(|| bin.parent().map(Path::to_path_buf))?
}

/// Read OpenXterm's entry from cargo's install record, `<root>/.crates2.json`.
///
/// Cargo keys each install as `"<name> <version> (<source>)"`, and a git
/// install's source is `git+<url>?branch=<branch>#<commit>`. Anything else
/// (a crates.io or path install, or no entry) is `None`: there is then no
/// repository to update from.
pub fn read_cargo_install(crates2_json: &str, root: &Path) -> Option<CargoInstall> {
    let record: serde_json::Value = serde_json::from_str(crates2_json).ok()?;
    let installs = record.get("installs")?.as_object()?;
    installs.iter().find_map(|(key, details)| {
        let ships_binary = details
            .get("bins")
            .and_then(|bins| bins.as_array())
            .is_some_and(|bins| bins.iter().any(|bin| bin == "openxterm"));
        if !ships_binary || !key.starts_with("openxterm ") {
            return None;
        }
        let source = key.split_once(" (")?.1.strip_suffix(')')?;
        let (location, rev) = source.strip_prefix("git+")?.rsplit_once('#')?;
        let (git_url, query) = match location.split_once('?') {
            Some((url, query)) => (url, Some(query)),
            None => (location, None),
        };
        let branch = query.and_then(|query| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix("branch="))
                .map(str::to_string)
        });
        let safe = |text: &str| !text.is_empty() && !text.starts_with('-');
        if !safe(git_url) || !rev.chars().all(|ch| ch.is_ascii_hexdigit()) || rev.len() < 7 {
            return None;
        }
        if branch.as_deref().is_some_and(|branch| !safe(branch)) {
            return None;
        }
        Some(CargoInstall {
            root: root.to_path_buf(),
            git_url: git_url.to_string(),
            branch,
            rev: rev.to_string(),
        })
    })
}

/// The argv asking the repository which commit `install`'s branch is at.
pub fn ls_remote_argv(install: &CargoInstall) -> Vec<String> {
    let reference = match &install.branch {
        Some(branch) => format!("refs/heads/{branch}"),
        None => "HEAD".to_string(),
    };
    vec![
        "git".to_string(),
        "ls-remote".to_string(),
        "--".to_string(),
        install.git_url.clone(),
        reference,
    ]
}

/// The commit in `git ls-remote` output for a single reference.
pub fn parse_ls_remote(output: &str) -> Option<String> {
    let rev = output.lines().next()?.split_whitespace().next()?;
    (rev.len() >= 7 && rev.chars().all(|ch| ch.is_ascii_hexdigit())).then(|| rev.to_string())
}

/// The argv that reinstalls from `install`'s repository and branch, over the
/// binary it installed: the command a user would type, so an update is no
/// different from the first install.
pub fn cargo_install_argv(install: &CargoInstall) -> Vec<String> {
    let mut argv = vec![
        "cargo".to_string(),
        "install".to_string(),
        "--git".to_string(),
        install.git_url.clone(),
    ];
    if let Some(branch) = &install.branch {
        argv.extend(["--branch".to_string(), branch.clone()]);
    }
    argv.extend([
        "--locked".to_string(),
        "--force".to_string(),
        "--root".to_string(),
        install.root.to_string_lossy().into_owned(),
        "openxterm".to_string(),
    ]);
    argv
}

/// Walk up from `start` looking for a directory holding both `.git` and
/// `Cargo.toml` - the checkout OpenXterm was built from.
pub fn find_checkout_root(start: &Path) -> Option<std::path::PathBuf> {
    start.ancestors().find_map(|dir| {
        (dir.join(".git").exists() && dir.join("Cargo.toml").is_file()).then(|| dir.to_path_buf())
    })
}

/// How many commits the checkout is behind upstream, from
/// `git rev-list --count HEAD..@{upstream}`.
///
/// Returns `None` for anything that is not a bare count, so a git error message
/// on stdout can never be mistaken for "0 commits behind" - which would tell
/// the user they are up to date when the check actually failed.
pub fn parse_commits_behind(output: &str) -> Option<u32> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse().ok()
}

/// Whether a working tree is clean, from `git status --porcelain`.
///
/// Any output at all means modified or untracked files are present. Updating
/// then would rebuild something other than upstream's code, so the updater
/// refuses rather than silently building a mix.
pub fn working_tree_is_clean(status_output: &str) -> bool {
    status_output.trim().is_empty()
}

/// The crate name from one of cargo's progress lines, if it is one.
///
/// Cargo only draws its own `Building [===>] 12/34` bar when stderr is a
/// terminal; piped, all we get is a `Compiling <crate> v<version>` line per
/// unit, so those are what the progress is counted from.
pub fn cargo_compiling_crate(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("Compiling ")
        .or_else(|| trimmed.strip_prefix("Fresh "))?;
    let name = rest.split_whitespace().next()?;
    (!name.is_empty()).then_some(name)
}

/// Whether a cargo line reports the build finished.
pub fn cargo_build_finished(line: &str) -> bool {
    line.trim_start().starts_with("Finished ")
}

/// How many packages `Cargo.lock` lists, used as the denominator for build
/// progress. Cargo never announces a total when its output is piped, so this
/// is the closest honest estimate available.
pub fn lockfile_package_count(lockfile: &str) -> usize {
    lockfile
        .lines()
        .filter(|line| line.trim() == "[[package]]")
        .count()
}

/// Build progress as a fraction, from crates reported compiled against the
/// lockfile total.
///
/// Deliberately never reaches 1.0: cargo skips crates that are already fresh
/// and compiles some units twice (build scripts), so the count is an estimate.
/// A bar that sat at 100% while the build carried on would be worse than one
/// that stops just short.
pub fn build_progress(compiled: usize, total: usize) -> f32 {
    if total == 0 {
        return 0.0;
    }
    ((compiled as f32 / total as f32) * 0.98).clamp(0.0, 0.98)
}

/// Where an `install.sh` run is, read from the lines it prints
/// ([`crate::controllers::update_flow::installer_phase`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReleasePhase {
    /// Downloading the release.
    Fetching,
    /// Checking checksum, signature, archive and binary.
    Verifying,
    /// Replacing the installed files: past the point where cancelling means
    /// nothing changed.
    Installing,
}

/// A step of the update flow, and what the UI shows for it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UpdateStage {
    /// Nothing started yet.
    Idle,
    /// Asking git whether upstream has moved.
    Checking,
    /// Upstream has nothing new.
    UpToDate,
    /// Upstream is ahead by this many commits.
    Behind(u32),
    /// The branch a cargo install came from is at a different commit:
    /// `(installed, latest)`.
    NewerCommit(String, String),
    /// Fast-forwarding the checkout.
    Pulling,
    /// Rebuilding; `(compiled, total, current crate)`.
    Building(usize, usize, String),
    /// A newer release exists; its tag, e.g. `v0.2.0`.
    ReleaseAvailable(String),
    /// The release installer is running.
    Release(ReleasePhase),
    /// Built or installed, and ready to restart into the new binary.
    Ready,
    /// Something went wrong; the message is shown verbatim.
    Failed(String),
}

impl UpdateStage {
    /// One-line description of where the update is.
    pub fn label(&self) -> String {
        match self {
            Self::Idle => "Not checked yet.".to_string(),
            Self::Checking => "Checking for updates\u{2026}".to_string(),
            Self::UpToDate => "OpenXterm is up to date.".to_string(),
            Self::Behind(1) => "1 new commit is available.".to_string(),
            Self::Behind(n) => format!("{n} new commits are available."),
            Self::NewerCommit(installed, latest) => format!(
                "A newer build is available: {} (installed: {}).",
                CargoInstall::short(latest),
                CargoInstall::short(installed)
            ),
            Self::Pulling => "Fetching the latest source\u{2026}".to_string(),
            Self::Building(done, total, crate_name) => {
                format!("Building\u{2026} ({done}/{total}) {crate_name}")
            }
            Self::ReleaseAvailable(tag) => format!("OpenXterm {tag} is available."),
            Self::Release(ReleasePhase::Fetching) => "Downloading the release\u{2026}".to_string(),
            Self::Release(ReleasePhase::Verifying) => {
                "Verifying the download and its signature\u{2026}".to_string()
            }
            Self::Release(ReleasePhase::Installing) => "Installing\u{2026}".to_string(),
            Self::Ready => "Update installed. Restart to use it.".to_string(),
            Self::Failed(error) => format!("Update failed: {error}"),
        }
    }

    /// Progress bar fraction, or `None` while there is nothing measurable to
    /// show (the bar is then hidden rather than sitting empty or animating a
    /// lie).
    pub fn progress(&self) -> Option<f32> {
        match self {
            Self::Pulling => Some(0.02),
            Self::Building(done, total, _) => Some(build_progress(*done, *total)),
            Self::Release(ReleasePhase::Fetching) => Some(0.15),
            Self::Release(ReleasePhase::Verifying) => Some(0.5),
            Self::Release(ReleasePhase::Installing) => Some(0.85),
            Self::Ready => Some(1.0),
            _ => None,
        }
    }

    /// Whether work is in flight, so the UI can disable the action buttons.
    pub const fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Pulling | Self::Building(..) | Self::Release(_)
        )
    }
}

/// Argv for the upstream-check steps, in order. Kept here so the exact git
/// invocations are visible and testable rather than scattered through the UI.
///
/// `--ff-only` is the safety property that matters: the updater can only ever
/// advance the checkout to upstream. It can never create a merge commit, and it
/// fails outright if local commits would be lost.
pub fn update_commands() -> Vec<Vec<&'static str>> {
    vec![
        vec!["git", "fetch", "--quiet"],
        vec!["git", "pull", "--ff-only", "--quiet"],
        vec!["cargo", "build", "--release", "--locked"],
    ]
}
