//! Optional on-disk terminal history, one file per remote host.
//!
//! When enabled, finalized scrollback lines from a remote session are
//! appended (as plain text) to a per-host log under the OpenXterm config
//! directory. Reconnecting to the same host keeps appending to the same
//! file, so a host accumulates a continuous history across sessions.
//! Retention bounds each file by line count, byte size, or not at all.
//!
//! History is opt-in: capturing session output can persist secrets that
//! were echoed to the terminal, so nothing is written unless the user
//! turns it on in Settings.

use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Subdirectory of the config directory holding per-host history files.
pub const HISTORY_DIR_NAME: &str = "history";

/// How much history a host's file retains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryRetention {
    /// Keep everything; the file only ever grows.
    Unlimited,
    /// Keep only the most recent `n` lines.
    Lines(usize),
    /// Keep only the most recent `n` bytes (trimmed to a line boundary).
    Bytes(u64),
}

/// Where an opened tab's output goes: the host's file, its retention, and the
/// session name its start and end markers carry
/// ([`crate::controllers::session_log`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryTarget {
    pub path: PathBuf,
    pub retention: HistoryRetention,
    pub label: String,
}

/// The current local time, broken down for a log marker.
///
/// `localtime_r` rather than a calendar crate: it already knows the system
/// zone, daylight saving included, and the offset it reports is what makes
/// the marker unambiguous.
pub fn local_now() -> crate::controllers::session_log::Stamp {
    local_stamp(std::time::SystemTime::now())
}

/// `at` in local time, broken down; see [`local_now`].
pub fn local_stamp(at: std::time::SystemTime) -> crate::controllers::session_log::Stamp {
    let now = at
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as libc::time_t)
        .unwrap_or(0);
    // SAFETY: `tm` is plain data that `localtime_r`/`gmtime_r` fill in; both
    // pointers are valid for the call and neither function keeps them. When
    // the zone cannot be read, UTC (`tm_gmtoff` 0) is still a true stamp.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&now, &mut tm).is_null() } {
        unsafe { libc::gmtime_r(&now, &mut tm) };
    }
    crate::controllers::session_log::Stamp {
        year: tm.tm_year + 1900,
        month: (tm.tm_mon + 1) as u8,
        day: tm.tm_mday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
        utc_offset_minutes: (tm.tm_gmtoff / 60) as i32,
    }
}

/// Copy buffer size for streaming file rewrites.
const COPY_CHUNK: usize = 16 * 1024;

/// Turn a host or IP into a safe, stable file name. The result never
/// contains a path separator or `..`, folds case so `Host` and `host`
/// share a file, and collapses every other non-alphanumeric byte to `_`,
/// so reconnecting to the same host always maps to the same file and a
/// hostile host string cannot escape the history directory.
pub fn history_file_name(host: &str) -> String {
    let mut name = String::with_capacity(host.len() + 4);
    for ch in host.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            name.push(ch.to_ascii_lowercase());
        } else if matches!(ch, '.' | '-' | ':') {
            // Common host punctuation is mapped to '_' so the name stays a
            // single flat path component (no dots that could form "..").
            name.push('_');
        } else {
            name.push('_');
        }
    }
    let trimmed = name.trim_matches('_');
    let base = if trimmed.is_empty() { "host" } else { trimmed };
    format!("{base}.log")
}

/// Path for a host's history file inside `dir`, or `None` when the host is
/// blank.
///
/// `dir` is passed in rather than resolved here: it is a user preference now
/// ([`crate::ui_prefs::UiPrefs::history_dir`]), not a fixed location.
pub fn history_path_for_host(dir: &Path, host: &str) -> Option<PathBuf> {
    if host.trim().is_empty() {
        return None;
    }
    Some(dir.join(history_file_name(host)))
}

/// An append-only per-host history file that enforces a retention bound.
pub struct HistoryLog {
    path: PathBuf,
    file: fs::File,
    retention: HistoryRetention,
    /// Bytes appended since the last retention check (drives hysteresis so
    /// the file is not rewritten on every append).
    bytes_since_check: u64,
    /// Lines appended since the last retention check (line-mode hysteresis).
    lines_since_check: u64,
}

impl HistoryLog {
    /// Open (creating parent directories and the file if needed) a host's
    /// history file for appending, enforcing retention on whatever is
    /// already stored.
    pub fn open(path: PathBuf, retention: HistoryRetention) -> io::Result<Self> {
        let file = crate::secure_storage::open_private_append(&path)?;
        let mut log = Self {
            path,
            file,
            retention,
            bytes_since_check: 0,
            lines_since_check: 0,
        };
        log.enforce()?;
        Ok(log)
    }

    /// Append lines (each written with a trailing newline), enforcing the
    /// retention bound once enough new data has accumulated. Errors are
    /// swallowed: a full disk or permission change must never take down the
    /// live terminal, only stop history from growing.
    pub fn append_lines(&mut self, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        let mut batch = String::new();
        for line in lines {
            batch.push_str(line);
            batch.push('\n');
        }
        if self.file.write_all(batch.as_bytes()).is_err() {
            return;
        }
        let _ = self.file.flush();
        self.bytes_since_check += batch.len() as u64;
        self.lines_since_check += lines.len() as u64;
        if self.should_check() {
            let _ = self.enforce();
            self.bytes_since_check = 0;
            self.lines_since_check = 0;
        }
    }

    /// Whether enough new data has accumulated to justify a retention pass.
    /// The interval scales with the cap so rewrite cost stays amortized.
    fn should_check(&self) -> bool {
        match self.retention {
            HistoryRetention::Unlimited => false,
            HistoryRetention::Bytes(cap) => self.bytes_since_check >= (cap / 8).max(64 * 1024),
            HistoryRetention::Lines(cap) => self.lines_since_check >= (cap as u64 / 8).max(1024),
        }
    }

    /// Trim the file to the retention bound if it is over. Uses a streamed
    /// tail copy so even a gigabyte-scale cap never loads the whole file
    /// into memory.
    fn enforce(&mut self) -> io::Result<()> {
        let cut = self.cut_offset()?;
        if cut == 0 {
            return Ok(());
        }
        self.rewrite_from(cut)
    }

    /// Byte offset the retained tail should start at (0 = keep everything).
    fn cut_offset(&mut self) -> io::Result<u64> {
        let len = self.file.metadata()?.len();
        match self.retention {
            HistoryRetention::Unlimited => Ok(0),
            HistoryRetention::Bytes(cap) => {
                if len <= cap {
                    return Ok(0);
                }
                // Start `cap` bytes from the end, then advance to the next
                // line boundary so the file never begins mid-line.
                let approx = len - cap;
                self.file.seek(SeekFrom::Start(approx))?;
                let mut byte = [0u8; 1];
                let mut offset = approx;
                loop {
                    match self.file.read(&mut byte)? {
                        0 => return Ok(approx.min(len)),
                        _ => {
                            offset += 1;
                            if byte[0] == b'\n' {
                                return Ok(offset);
                            }
                        }
                    }
                }
            }
            HistoryRetention::Lines(cap) => {
                if cap == 0 {
                    return Ok(len);
                }
                let total = self.count_newlines()?;
                if total <= cap as u64 {
                    return Ok(0);
                }
                // Skip the first (total - cap) newlines; the byte just past
                // the last skipped newline is where the retained tail starts.
                let skip = total - cap as u64;
                self.offset_after_newline(skip)
            }
        }
    }

    /// Count `\n` bytes in the file (streamed).
    fn count_newlines(&mut self) -> io::Result<u64> {
        self.file.seek(SeekFrom::Start(0))?;
        let mut chunk = [0u8; COPY_CHUNK];
        let mut count = 0u64;
        loop {
            let read = self.file.read(&mut chunk)?;
            if read == 0 {
                break;
            }
            count += chunk[..read].iter().filter(|&&b| b == b'\n').count() as u64;
        }
        Ok(count)
    }

    /// Byte offset immediately after the `skip`-th newline (streamed).
    fn offset_after_newline(&mut self, skip: u64) -> io::Result<u64> {
        self.file.seek(SeekFrom::Start(0))?;
        let mut chunk = [0u8; COPY_CHUNK];
        let mut seen = 0u64;
        let mut offset = 0u64;
        loop {
            let read = self.file.read(&mut chunk)?;
            if read == 0 {
                return Ok(offset);
            }
            for &byte in &chunk[..read] {
                offset += 1;
                if byte == b'\n' {
                    seen += 1;
                    if seen == skip {
                        return Ok(offset);
                    }
                }
            }
        }
    }

    /// Rewrite the file keeping only bytes from `cut` onward, via a temp
    /// file and atomic rename, then reopen the append handle at the end.
    fn rewrite_from(&mut self, cut: u64) -> io::Result<()> {
        let path = self.path.clone();
        let source = &mut self.file;
        crate::secure_storage::replace_private_atomic_with(&path, |dest| {
            source.seek(SeekFrom::Start(cut))?;
            let mut chunk = [0u8; COPY_CHUNK];
            loop {
                let read = source.read(&mut chunk)?;
                if read == 0 {
                    break;
                }
                dest.write_all(&chunk[..read])?;
            }
            Ok(())
        })?;
        self.file = crate::secure_storage::open_private_append(&self.path)?;
        Ok(())
    }
}

/// Number of bytes in one megabyte / gigabyte, for the size-based cap.
pub const BYTES_PER_MB: u64 = 1024 * 1024;
pub const BYTES_PER_GB: u64 = 1024 * 1024 * 1024;

/// Smallest byte cap that still leaves a useful tail.
pub const MIN_HISTORY_BYTES: u64 = 64 * 1024;
/// Largest byte cap; bounds rewrite cost on trimming.
pub const MAX_HISTORY_BYTES: u64 = 4 * BYTES_PER_GB;
/// Line-cap bounds.
pub const MIN_HISTORY_LINES: usize = 100;
pub const MAX_HISTORY_LINES: usize = 5_000_000;

/// Clamp a byte cap to the supported range.
pub fn clamp_history_bytes(bytes: u64) -> u64 {
    bytes.clamp(MIN_HISTORY_BYTES, MAX_HISTORY_BYTES)
}

/// Clamp a line cap to the supported range.
pub fn clamp_history_lines(lines: usize) -> usize {
    lines.clamp(MIN_HISTORY_LINES, MAX_HISTORY_LINES)
}

/// Read a history file's full text (used by tests and callers that want to
/// display stored history). Missing files read as empty.
pub fn read_history(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
