//! Session folders as a tree.
//!
//! A session's folder is a `/`-separated path ("Production/Databases"), the
//! form MobaXterm's bookmark folders import as. The sidebar listed each path
//! as its own flat group, so a subfolder sat beside its parent instead of
//! inside it. These rows put it inside, while every per-folder setting
//! (collapsed, colour, lock) stays keyed by the full path it always was.

use std::collections::BTreeSet;

/// One folder header in the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderRow {
    /// The full path: the key for everything stored about the folder.
    pub path: String,
    /// What the header shows: the last component of the path.
    pub name: String,
    /// How many folders it is nested inside.
    pub depth: usize,
}

/// The folder headers for `folders` (the non-empty folders sessions are in),
/// parents first and each subtree in order, with any parent that holds no
/// session itself added so its subfolders have somewhere to sit. Empty
/// components (`a//b`, a trailing `/`) are ignored.
pub fn folder_rows<'a>(folders: impl IntoIterator<Item = &'a str>) -> Vec<FolderRow> {
    let mut paths: BTreeSet<Vec<String>> = BTreeSet::new();
    for folder in folders {
        let parts: Vec<String> = folder
            .split('/')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect();
        for end in 1..=parts.len() {
            paths.insert(parts[..end].to_vec());
        }
    }
    // Ordering the component lists, not the joined strings, is what keeps a
    // subtree together: as text, "Prod-old" would sort between "Prod" and
    // "Prod/db".
    paths
        .into_iter()
        .map(|parts| FolderRow {
            path: parts.join("/"),
            name: parts.last().cloned().unwrap_or_default(),
            depth: parts.len() - 1,
        })
        .collect()
}

/// The folder key a session's stored folder belongs under: its path with
/// empty components dropped, as [`folder_rows`] reads it.
pub fn normalized_folder(folder: &str) -> String {
    folder
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Whether the folder at `path` is out of sight because a folder it is
/// inside is collapsed. Its own collapsed state does not hide its header.
pub fn hidden_by_collapsed_parent(path: &str, is_collapsed: impl Fn(&str) -> bool) -> bool {
    let mut ancestor = String::new();
    let parts: Vec<&str> = path.split('/').collect();
    for part in &parts[..parts.len().saturating_sub(1)] {
        if !ancestor.is_empty() {
            ancestor.push('/');
        }
        ancestor.push_str(part);
        if is_collapsed(&ancestor) {
            return true;
        }
    }
    false
}
