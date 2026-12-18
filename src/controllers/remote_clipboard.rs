//! Copy, Cut and Paste in the remote file browser.
//!
//! What was copied is held as paths on the session it was copied from, and
//! pastes only into that session's browser: a paste never carries files to
//! another host or another identity. Pasting where a name is taken never
//! overwrites; the pasted entry gets a free name, as file managers do
//! (`report copy.txt`, `report copy 2.txt`).

/// One copied or cut entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipEntry {
    /// Absolute remote path.
    pub path: String,
    pub directory: bool,
}

/// What Copy or Cut put on the browser's clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteClipboard {
    pub session: String,
    pub entries: Vec<ClipEntry>,
    /// Cut: the paste moves them. Copy: it copies them.
    pub cut: bool,
}

impl RemoteClipboard {
    /// Whether this can be pasted into `session`'s browser.
    pub fn pastes_into(&self, session: &str) -> bool {
        self.session == session && !self.entries.is_empty()
    }
}

/// One step of a paste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasteStep {
    pub from: String,
    pub to: String,
    pub directory: bool,
    /// Move rather than copy.
    pub moves: bool,
}

/// A paste worked out: what runs, and what was refused and why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paste {
    pub steps: Vec<PasteStep>,
    pub refused: Vec<String>,
}

/// Work out pasting `clipboard` into the folder `into`, which holds the
/// names `taken`.
///
/// A folder cannot go into itself or below itself. Moving something into the
/// folder it is already in does nothing and is left out. Every destination
/// name is free in `into`, among the names already there and the ones this
/// paste gives out.
pub fn plan_paste(clipboard: &RemoteClipboard, into: &str, taken: &[&str]) -> Paste {
    let into = match into.trim_end_matches('/') {
        "" => "/",
        trimmed => trimmed,
    };
    let mut used: Vec<String> = taken.iter().map(|name| name.to_string()).collect();
    let mut paste = Paste::default();
    for entry in &clipboard.entries {
        let path = entry.path.trim_end_matches('/');
        let (parent, name) = match path.rfind('/') {
            Some(0) => ("/", &path[1..]),
            Some(index) => (&path[..index], &path[index + 1..]),
            None => continue,
        };
        if name.is_empty() {
            continue;
        }
        if entry.directory
            && (into == path
                || into
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('/')))
        {
            paste
                .refused
                .push(format!("{name}: a folder cannot be pasted inside itself"));
            continue;
        }
        if clipboard.cut && parent == into {
            continue;
        }
        let free = free_name(name, entry.directory, &used);
        used.push(free.clone());
        paste.steps.push(PasteStep {
            from: path.to_string(),
            to: if into == "/" {
                format!("/{free}")
            } else {
                format!("{into}/{free}")
            },
            directory: entry.directory,
            moves: clipboard.cut,
        });
    }
    paste
}

/// `name` if it is not taken, else `stem copy.ext`, `stem copy 2.ext`, …
///
/// A folder's name is not split at a dot, and neither is a name whose only
/// dot leads it (`.bashrc`).
pub fn free_name(name: &str, directory: bool, taken: &[String]) -> String {
    let is_free = |candidate: &str| !taken.iter().any(|used| used == candidate);
    if is_free(name) {
        return name.to_string();
    }
    let (stem, extension) = match name.rfind('.') {
        Some(index) if !directory && index > 0 => (&name[..index], &name[index..]),
        _ => (name, ""),
    };
    let mut number = 1;
    loop {
        let candidate = if number == 1 {
            format!("{stem} copy{extension}")
        } else {
            format!("{stem} copy {number}{extension}")
        };
        if is_free(&candidate) {
            return candidate;
        }
        number += 1;
    }
}
