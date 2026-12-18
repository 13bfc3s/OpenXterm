//! The hover card on a file listing row: everything the narrow columns
//! abbreviate or cut off, spelled out.
//!
//! The columns say "1.2 MiB", "3h ago" and `755`, which is enough to scan a
//! folder by but not to answer "exactly how big", "when exactly" or "who can
//! write this". The card answers those without a trip to the terminal.

use crate::controllers::session_log::Stamp;
use crate::file_browser::EntryKind;

/// What is known about one row.
#[derive(Clone, Copy, Debug)]
pub struct EntryFacts<'a> {
    pub kind: EntryKind,
    pub size: u64,
    /// Where a link points, when the listing said.
    pub symlink_target: Option<&'a str>,
    /// Octal mode bits as listed (`"755"`, `"1777"`), when the listing said.
    pub permissions: Option<&'a str>,
    /// When it was modified, in local time, when the listing said.
    pub modified: Option<Stamp>,
    /// The same, relative to now (`"3h ago"`), as the column shows it.
    pub modified_relative: &'a str,
}

/// The card's rows, label then value, in display order.
pub fn entry_details(facts: EntryFacts<'_>) -> Vec<(&'static str, String)> {
    let directory = facts.kind == EntryKind::Directory;
    let mut rows = Vec::new();
    rows.push((
        "Type",
        match facts.kind {
            EntryKind::Directory => "Folder".to_string(),
            EntryKind::File => "File".to_string(),
            EntryKind::Symlink => match facts.symlink_target {
                Some(target) => format!("Link to {target}"),
                None => "Link (double-click to open it as a folder)".to_string(),
            },
            EntryKind::Other => "Special file".to_string(),
        },
    ));
    if !directory {
        rows.push(("Size", exact_size(facts.size)));
    }
    if let Some(stamp) = facts.modified {
        rows.push((
            "Modified",
            format!("{} ({})", stamp_text(&stamp), facts.modified_relative),
        ));
    }
    if let Some(octal) = facts.permissions {
        if let (Some(symbolic), Some(meaning)) = (
            symbolic_permissions(octal),
            permissions_meaning(octal, directory),
        ) {
            rows.push(("Permissions", format!("{symbolic} ({octal})")));
            rows.push(("", meaning));
        }
    }
    rows
}

/// `1,234,567 bytes`, with the short form first when it says something more.
pub fn exact_size(bytes: u64) -> String {
    let digits = bytes.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let unit = if bytes == 1 { "byte" } else { "bytes" };
    if bytes < 1024 {
        format!("{grouped} {unit}")
    } else {
        format!(
            "{} ({grouped} {unit})",
            crate::file_browser::format_size(bytes)
        )
    }
}

/// `2026-10-28 08:34`, local time; just the date at exactly midnight.
///
/// A listing gives files older than about six months a date and no time
/// (`Apr 17  2026`), which reads back as midnight to the second. Showing
/// `00:00` for those would state a time nobody knows. A file really saved in
/// that first second of a day loses only its time.
pub fn stamp_text(stamp: &Stamp) -> String {
    if (stamp.hour, stamp.minute, stamp.second) == (0, 0, 0) {
        return format!("{:04}-{:02}-{:02}", stamp.year, stamp.month, stamp.day);
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute
    )
}

fn mode(octal: &str) -> Option<u32> {
    u32::from_str_radix(octal, 8)
        .ok()
        .filter(|mode| *mode <= 0o7777)
}

/// `rwxr-xr-x` for `755`, with the setuid, setgid and sticky bits shown where
/// `ls` shows them (`s`/`S`, `t`/`T`).
pub fn symbolic_permissions(octal: &str) -> Option<String> {
    let mode = mode(octal)?;
    let mut text = String::with_capacity(9);
    for (shift, special, letter) in [(6, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')] {
        let bits = (mode >> shift) & 0o7;
        text.push(if bits & 0o4 != 0 { 'r' } else { '-' });
        text.push(if bits & 0o2 != 0 { 'w' } else { '-' });
        let execute = bits & 0o1 != 0;
        text.push(match (mode & special != 0, execute) {
            (true, true) => letter,
            (true, false) => letter.to_ascii_uppercase(),
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    Some(text)
}

/// `Owner: read, write, open · Group: read, open · Others: none`.
///
/// "Open" for a folder, "run" for a file: the execute bit means entering a
/// folder, and that is what people get wrong about it.
pub fn permissions_meaning(octal: &str, directory: bool) -> Option<String> {
    let mode = mode(octal)?;
    let execute = if directory { "open" } else { "run" };
    let who = [("Owner", 6), ("Group", 3), ("Others", 0)].map(|(name, shift)| {
        let bits = (mode >> shift) & 0o7;
        let mut can = Vec::new();
        if bits & 0o4 != 0 {
            can.push("read");
        }
        if bits & 0o2 != 0 {
            can.push("write");
        }
        if bits & 0o1 != 0 {
            can.push(execute);
        }
        let can = if can.is_empty() {
            "none".to_string()
        } else {
            can.join(", ")
        };
        format!("{name}: {can}")
    });
    Some(who.join(" · "))
}
