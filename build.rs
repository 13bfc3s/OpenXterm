//! Records which source commit this binary is built from (see
//! `src/controllers/build_identity.rs`), as `OPENXTERM_COMMIT` and
//! `OPENXTERM_COMMIT_MODIFIED`. Never fails the build: an unknown commit is
//! reported as unknown.

#[path = "src/controllers/build_identity.rs"]
#[allow(dead_code)]
mod build_identity;

use std::path::Path;
use std::process::Command;

use build_identity::{
    from_cargo_vcs_info, modified_from_status, short_commit_from_cargo_checkout, valid_commit,
    BuildIdentity,
};

/// Watch `path` for changes. Only an existing one: cargo treats a missing
/// path as always changed, which would rerun this on every build.
fn watch(path: &Path) {
    if path.exists() {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        // The checkout may belong to another user (a container's read-only
        // mount, a CI workspace); this build only reads it.
        .args(["-c", "safe.directory=*"])
        .args(args)
        // Never take the index lock: the tree may be read-only, and a build
        // must not write to the source it builds.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn identify(dir: &Path) -> BuildIdentity {
    if let Some(commit) = git(dir, &["rev-parse", "HEAD"]).and_then(|out| valid_commit(&out)) {
        // Rebuild when the commit or the index moves.
        if let Some(git_dir) = git(dir, &["rev-parse", "--absolute-git-dir"]) {
            let git_dir = Path::new(git_dir.trim());
            for file in ["HEAD", "index", "packed-refs"] {
                watch(&git_dir.join(file));
            }
            if let Some(reference) = git(dir, &["symbolic-ref", "-q", "HEAD"]) {
                watch(&git_dir.join(reference.trim()));
            }
        }
        let modified = git(dir, &["status", "--porcelain", "--untracked-files=no"])
            .map(|status| modified_from_status(&status));
        return BuildIdentity {
            commit: Some(commit),
            modified,
        };
    }
    if let Some(identity) = std::fs::read_to_string(dir.join(".cargo_vcs_info.json"))
        .ok()
        .and_then(|json| from_cargo_vcs_info(&json))
    {
        return identity;
    }
    BuildIdentity {
        commit: None,
        modified: None,
    }
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    // Any source change can change "modified", so look again when one does.
    for path in [
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        ".cargo_vcs_info.json",
    ] {
        watch(&dir.join(path));
    }
    let identity = identify(&dir);
    let (commit, modified) = match &identity.commit {
        Some(commit) => (
            commit.clone(),
            match identity.modified {
                Some(true) => "1",
                Some(false) => "0",
                None => "",
            },
        ),
        None => (String::new(), ""),
    };
    // A cargo git checkout always has git metadata, but should git itself be
    // missing on the build machine its directory name still names the commit.
    let short = if commit.is_empty() {
        short_commit_from_cargo_checkout(&dir.to_string_lossy()).unwrap_or_default()
    } else {
        String::new()
    };
    println!("cargo:rustc-env=OPENXTERM_COMMIT={commit}");
    println!("cargo:rustc-env=OPENXTERM_COMMIT_SHORT={short}");
    println!("cargo:rustc-env=OPENXTERM_COMMIT_MODIFIED={modified}");
}
