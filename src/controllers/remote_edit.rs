//! Writing an edited remote file back without losing someone else's change.
//!
//! A file opened for editing is downloaded, edited locally, then uploaded
//! over the original. Between the download and the upload, anyone (another
//! admin, a deploy, the same user in a second tab) can change the server copy,
//! and a blind upload silently discards their change. So the copy as it was
//! first downloaded is kept as the base. Before writing back, the server's
//! current copy is fetched and compared with it, byte for byte. If it differs,
//! the user decides; nothing is overwritten on the way.

/// What the server copy looks like compared to the base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteBack {
    /// Unchanged since it was opened: upload.
    Upload,
    /// Changed on the server since it was opened.
    Changed,
    /// Gone from the server since it was opened.
    Deleted,
}

/// Compare the server's current copy (`None` when it no longer exists) with
/// the base the edit started from.
pub fn write_back(base: &[u8], server: Option<&[u8]>) -> WriteBack {
    match server {
        None => WriteBack::Deleted,
        Some(server) if server == base => WriteBack::Upload,
        Some(_) => WriteBack::Changed,
    }
}

/// Whether a failed download says the file does not exist, as opposed to a
/// failure that says nothing about the file (network, permissions). Only the
/// first may be read as "deleted on the server"; anything else must stop the
/// write-back rather than be guessed at.
pub fn says_missing(error: &str) -> bool {
    let error = error.to_ascii_lowercase();
    error.contains("not found") || error.contains("no such file")
}

/// What an edit tracks once "Save mine beside it" has uploaded the side copy,
/// and what to tell the user.
///
/// The edit follows the side copy: it is the user's own file now, holding
/// exactly what they have, so nothing is left "not uploaded" (no false
/// warning at quit) and an editor still open on the local copy keeps saving
/// somewhere safe, checked for conflicts like any other file. The original
/// keeps the other person's change untouched. Ending the edit instead would
/// strand any later save in an editor that is still open.
pub struct SideCopySaved {
    /// The remote file the edit now writes back to.
    pub follows: String,
    pub notice: String,
}

pub fn side_copy_saved(original: &str, side_copy: &str) -> SideCopySaved {
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    SideCopySaved {
        follows: side_copy.to_string(),
        notice: format!(
            "Saved yours as {}; {} keeps their changes. Further uploads of this edit go to {}.",
            name(side_copy),
            name(original),
            name(side_copy)
        ),
    }
}

/// Where "Save mine beside it" puts the local version: the same folder, the
/// same name with `.mine-<stamp>` before the extension, so it sorts next to
/// the original and keeps its type (`app.yaml` → `app.mine-20261028-023001.yaml`).
/// A dotfile with no other dot keeps its leading dot (`.bashrc` →
/// `.bashrc.mine-…`).
pub fn side_copy_path(remote_path: &str, stamp: &str) -> String {
    let (dir, name) = match remote_path.rfind('/') {
        Some(slash) => (&remote_path[..=slash], &remote_path[slash + 1..]),
        None => ("", remote_path),
    };
    let split = name
        .rfind('.')
        .filter(|&dot| dot > 0)
        .map(|dot| (&name[..dot], &name[dot..]));
    match split {
        Some((stem, extension)) => format!("{dir}{stem}.mine-{stamp}{extension}"),
        None => format!("{dir}{name}.mine-{stamp}"),
    }
}

/// `YYYYMMDD-HHMMSS` for [`side_copy_path`].
pub fn compact_stamp(stamp: &crate::controllers::session_log::Stamp) -> String {
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute, stamp.second
    )
}

/// The Downloads folder named in an XDG `user-dirs.dirs` file, e.g.
/// `XDG_DOWNLOAD_DIR="$HOME/Downloads"`, with `$HOME` expanded. `None` when
/// the file does not name one, or names `$HOME` itself (the spec's way of
/// saying "disabled").
pub fn downloads_dir_from_user_dirs(contents: &str, home: &str) -> Option<String> {
    let value = contents.lines().find_map(|line| {
        line.trim()
            .strip_prefix("XDG_DOWNLOAD_DIR=")
            .map(|value| value.trim().trim_matches('"'))
    })?;
    let expanded = match value.strip_prefix("$HOME") {
        Some(rest) => format!("{}{rest}", home.trim_end_matches('/')),
        None if value.starts_with('/') => value.to_string(),
        // The spec allows only `$HOME/...` or an absolute path.
        None => return None,
    };
    let disabled = expanded.trim_end_matches('/') == home.trim_end_matches('/');
    (!disabled).then_some(expanded)
}

/// What double-clicking a row in a file listing does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowOpen {
    /// Go into it as a folder. A link goes in too: the host decides whether
    /// it is one, and says so if not.
    Enter,
    /// Open a copy in the editor, as the menu's Edit does.
    Edit,
    /// Nothing: a device, socket or pipe, or a local file (there is no
    /// remote copy to edit).
    Nothing,
}

/// What double-clicking a row of `kind` does, in a remote listing or not.
pub fn row_open(kind: crate::file_browser::EntryKind, remote: bool) -> RowOpen {
    use crate::file_browser::EntryKind;
    match kind {
        EntryKind::Directory | EntryKind::Symlink => RowOpen::Enter,
        EntryKind::File if remote => RowOpen::Edit,
        EntryKind::File | EntryKind::Other => RowOpen::Nothing,
    }
}

/// A file's size and modification time: enough to tell that it was saved
/// without reading it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub len: u64,
    pub modified: Option<std::time::SystemTime>,
}

/// What [`SaveWatch::observe`] found for one open file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Observed {
    /// The local copy holds a save that is not on the server yet.
    pub unsent: bool,
    /// It has only just started to: the moment to say so, once.
    pub newly: bool,
}

/// Which files open for editing hold a save that has not been uploaded.
///
/// An edit is unsent while the local copy differs from its base, the copy as
/// last downloaded or uploaded. Comparing the bytes on every check would read
/// every open file once a second, so the comparison runs only when the size
/// or modification time of either file has changed since the last one.
#[derive(Debug)]
pub struct SaveWatch<K> {
    seen: std::collections::HashMap<K, Seen>,
}

#[derive(Debug)]
struct Seen {
    local: Option<FileStamp>,
    base: Option<FileStamp>,
    unsent: bool,
}

impl<K> Default for SaveWatch<K> {
    fn default() -> Self {
        Self {
            seen: std::collections::HashMap::new(),
        }
    }
}

impl<K: Eq + std::hash::Hash> SaveWatch<K> {
    /// Record the current stamps of an edit's local copy and base (`None` for
    /// a file that cannot be read). `differs` compares their bytes, and is
    /// called only when a stamp changed. The first sight of an edit never
    /// counts as new: there was no earlier state to change from.
    pub fn observe(
        &mut self,
        key: K,
        local: Option<FileStamp>,
        base: Option<FileStamp>,
        differs: impl FnOnce() -> bool,
    ) -> Observed {
        match self.seen.get_mut(&key) {
            Some(seen) if seen.local == local && seen.base == base => Observed {
                unsent: seen.unsent,
                newly: false,
            },
            Some(seen) => {
                let unsent = differs();
                let newly = unsent && !seen.unsent;
                *seen = Seen {
                    local,
                    base,
                    unsent,
                };
                Observed { unsent, newly }
            }
            None => {
                let unsent = differs();
                self.seen.insert(
                    key,
                    Seen {
                        local,
                        base,
                        unsent,
                    },
                );
                Observed {
                    unsent,
                    newly: false,
                }
            }
        }
    }

    /// Whether the edit held an unsent save at the last check.
    pub fn unsent(&self, key: &K) -> bool {
        self.seen.get(key).is_some_and(|seen| seen.unsent)
    }

    /// Forget every edit `keep` says is no longer open.
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.seen.retain(|key, _| keep(key));
    }
}
