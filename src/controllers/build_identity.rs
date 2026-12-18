//! Which source this binary was built from: the commit, and whether the tree
//! had changes on top of it.
//!
//! `build.rs` asks, in order: git itself (for a checkout, including cargo's
//! own `cargo install --git` checkout and a read-only container mount);
//! `.cargo_vcs_info.json`, which `cargo package` writes into a source
//! tarball; the commit cargo puts in a git checkout's directory name. Failing
//! all of those the commit is unknown, which is reported as such rather than
//! failing the build.
//!
//! Plain `std` only: `build.rs` includes this file directly, so the tests
//! exercise exactly what the build runs.

/// The source a build came from, as far as it could be told.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BuildIdentity {
    /// The full commit hash, lowercase hex.
    pub commit: Option<String>,
    /// Whether tracked files differed from that commit; `None` when it could
    /// not be told (a cargo checkout path names a commit but not its state).
    pub modified: Option<bool>,
}

impl BuildIdentity {
    /// The `--version` line under `OpenXterm <version>`, and the About
    /// window's: `commit 1a2b3c4d5e6f`, `… (modified)`, or `commit unknown`.
    pub fn describe(&self) -> String {
        match &self.commit {
            None => "commit unknown".to_string(),
            Some(commit) => {
                let short = &commit[..commit.len().min(12)];
                match self.modified {
                    Some(true) => format!("commit {short} (modified)"),
                    _ => format!("commit {short}"),
                }
            }
        }
    }

    /// Read back from the values `build.rs` exported (each empty when
    /// unknown): a full commit, else a short one from a cargo checkout path.
    pub fn from_build_env(commit: &str, short: &str, modified: &str) -> Self {
        let commit = valid_commit(commit).or_else(|| {
            let short = short.trim();
            let ok =
                (7..=40).contains(&short.len()) && short.bytes().all(|b| b.is_ascii_hexdigit());
            ok.then(|| short.to_ascii_lowercase())
        });
        Self {
            modified: match (commit.is_some(), modified) {
                (true, "1") => Some(true),
                (true, "0") => Some(false),
                _ => None,
            },
            commit,
        }
    }
}

/// A full commit hash (40 hex for SHA-1, 64 for SHA-256 repositories),
/// lowercased; anything else is not taken as one.
pub fn valid_commit(text: &str) -> Option<String> {
    let text = text.trim();
    let hex = text.bytes().all(|byte| byte.is_ascii_hexdigit());
    (hex && matches!(text.len(), 40 | 64)).then(|| text.to_ascii_lowercase())
}

/// `git status --porcelain --untracked-files=no` output: modified when any
/// tracked file differs. Untracked files are not the build's source.
pub fn modified_from_status(porcelain: &str) -> bool {
    porcelain.lines().any(|line| !line.trim().is_empty())
}

/// The `{"git": {"sha1": "…", "dirty": true}}` that `cargo package` writes
/// as `.cargo_vcs_info.json`. Read by hand: no JSON library in a build script.
pub fn from_cargo_vcs_info(json: &str) -> Option<BuildIdentity> {
    let after = json.split("\"sha1\"").nth(1)?;
    let value = after.split('"').nth(1)?;
    let commit = valid_commit(value)?;
    let dirty = json.split("\"dirty\"").nth(1).map(|rest| {
        rest.trim_start_matches([' ', ':', '\t', '\n'])
            .starts_with("true")
    });
    Some(BuildIdentity {
        commit: Some(commit),
        modified: Some(dirty.unwrap_or(false)),
    })
}

/// The commit in a cargo git checkout's path,
/// `…/git/checkouts/<name>-<hash>/<short commit>/…`. Short, so it is kept as
/// given; whether the tree was modified is unknown.
pub fn short_commit_from_cargo_checkout(path: &str) -> Option<String> {
    let rest = path.split("/git/checkouts/").nth(1)?;
    let short = rest.split('/').nth(1)?;
    let ok = (7..=40).contains(&short.len()) && short.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| short.to_ascii_lowercase())
}
