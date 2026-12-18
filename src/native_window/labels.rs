//! File, entry and settings-page labels and icons.

use super::*;

/// Filename for a saved terminal transcript.
///
/// The tab title becomes the stem, so a saved file is recognizable, but it is
/// sanitized to a single safe path component: a title is arbitrary text from
/// the remote host's window-title escape sequence, so it can contain slashes,
/// dots, or newlines. The timestamp keeps repeated saves from overwriting each
/// other.
pub fn terminal_text_filename(title: &str, unix_secs: u64) -> String {
    let mut stem: String = title
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect();
    while stem.contains("--") {
        stem = stem.replace("--", "-");
    }
    let stem = stem.trim_matches('-');
    let stem = if stem.is_empty() { "terminal" } else { stem };
    // Bounded so a pathological title cannot exceed the filesystem's name limit.
    let stem: String = stem.chars().take(60).collect();
    format!("openxterm-{stem}-{unix_secs}.txt")
}

/// What the status bar calls this machine, in the place a remote session shows
/// its name. Also the fallback for the `host` metric until the first sample
/// reports the real hostname.
pub const LOCAL_HOST_STATS_TITLE: &str = "This machine";

/// How often the status bar's metrics are re-gathered.
///
/// The remote form pays an `ssh` handshake for each one; the local form is a
/// `sh -c` reading `/proc`. Three seconds was chosen for the remote case and
/// is kept for both, so a pane switch does not change how fast the numbers
/// move.
pub const HOST_STATS_INTERVAL: std::time::Duration = std::time::Duration::from_secs(3);

/// The row shown at the top of a listing to go up one directory. Real file
/// managers offer this as a row, not only as a toolbar button, so navigation
/// stays where the user's pointer already is.
pub const PARENT_DIR_ROW: &str = "..";

/// Icon for a directory-listing row, so a folder is recognizable at a glance
/// instead of being spelled out as a `[dir]` text prefix.
pub const fn file_entry_icon(kind: EntryKind) -> &'static str {
    use egui_phosphor::regular as ph;
    match kind {
        EntryKind::Directory => ph::FOLDER,
        EntryKind::File => ph::FILE,
        EntryKind::Symlink => ph::LINK_SIMPLE,
        EntryKind::Other => ph::QUESTION,
    }
}

/// The listing's Type column text.
pub const fn entry_kind_label(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Directory => "directory",
        EntryKind::File => "file",
        EntryKind::Symlink => "symlink",
        EntryKind::Other => "other",
    }
}

/// A one-line summary of a directory's contents, shown under the listing.
///
/// Without it an empty directory is indistinguishable from a failed listing -
/// both render as nothing but column headers - and there is no way to see how
/// much is in a large directory without scrolling it.
pub fn directory_summary(entries: &[&crate::file_browser::DirEntryInfo]) -> String {
    if entries.is_empty() {
        return "empty directory".to_string();
    }
    let folders = entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Directory)
        .count();
    let files = entries.len() - folders;
    let bytes: u64 = entries
        .iter()
        .filter(|entry| entry.kind != EntryKind::Directory)
        .map(|entry| entry.size)
        .sum();

    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let mut parts = Vec::new();
    if folders > 0 {
        parts.push(plural(folders, "folder", "folders"));
    }
    if files > 0 {
        parts.push(plural(files, "file", "files"));
        if bytes > 0 {
            parts.push(crate::file_browser::format_size(bytes));
        }
    }
    parts.join(" \u{b7} ")
}

/// Coarse "last modified" label for a listing row. Deliberately low
/// resolution, matching the recents list: the exact timestamp is rarely what
/// the user is after, and this needs no date library.
pub fn modified_label(
    modified: Option<std::time::SystemTime>,
    now: std::time::SystemTime,
) -> String {
    let secs = |time: std::time::SystemTime| {
        time.duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .ok()
    };
    match (modified.and_then(secs), secs(now)) {
        (Some(then), Some(now)) => relative_time_label(then, now),
        // A listing that carries no mtime (some SFTP servers) shows a dash
        // rather than a misleading "just now".
        _ => "\u{2014}".to_string(),
    }
}

/// The Settings pages' icons, and the search that leads to them.
///
/// The pages themselves - their order, their labels, the line each one uses to
/// say what it covers, every setting on them and the words someone would search
/// for - are [`crate::controllers::settings_catalog`], which needs no frame to
/// answer any of that. Only the glyph is here, because only the glyph is a
/// drawing decision.
///
/// Every glyph is listed in [`crate::terminal_fonts::UI_ICON_GLYPHS`], so the
/// font test proves it rasterizes as an icon rather than as a Powerline
/// separator - which is exactly how the Fullscreen button once drew a padlock.
pub const fn settings_page_icon(
    page: crate::controllers::settings_catalog::SettingsPage,
) -> &'static str {
    use crate::controllers::settings_catalog::SettingsPage;
    use egui_phosphor::regular as ph;
    match page {
        SettingsPage::General => ph::SLIDERS_HORIZONTAL,
        SettingsPage::Appearance => ph::PALETTE,
        SettingsPage::Terminal => ph::TERMINAL_WINDOW,
        SettingsPage::Clipboard => ph::CLIPBOARD_TEXT,
        SettingsPage::Logging => ph::FLOPPY_DISK,
        SettingsPage::Snippets => ph::CODE,
    }
}
