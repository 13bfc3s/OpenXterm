//! Moving a remote entry by dragging it onto a folder in the same listing.
//!
//! A drop that would do nothing (onto itself, into the folder it is already
//! in) or cannot be done (a folder into its own subtree) is no drop at all, so
//! the listing does not outline it and nothing runs.

/// Where `entry` would end up if dropped onto `folder`, both absolute remote
/// paths; `None` when the drop would do nothing or cannot be done.
pub fn moved_into(entry: &str, folder: &str) -> Option<String> {
    let entry = entry.trim_end_matches('/');
    let folder = match folder.trim_end_matches('/') {
        "" if folder.starts_with('/') => "/",
        trimmed => trimmed,
    };
    let (parent, name) = match entry.rfind('/') {
        Some(0) => ("/", &entry[1..]),
        Some(index) => (&entry[..index], &entry[index + 1..]),
        None => ("", entry),
    };
    if name.is_empty() || folder.is_empty() || parent == folder || folder == entry {
        return None;
    }
    // A folder cannot go inside itself.
    if folder
        .strip_prefix(entry)
        .is_some_and(|rest| rest.starts_with('/'))
    {
        return None;
    }
    Some(if folder == "/" {
        format!("/{name}")
    } else {
        format!("{folder}/{name}")
    })
}
