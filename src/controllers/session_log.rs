//! What a host's on-disk log says around the output itself.
//!
//! A host's history file keeps growing across connections
//! ([`crate::terminal_history`]), so without boundaries one session's output
//! runs straight into the next. Each session is framed by a start and an end
//! line carrying the local time, and the screen still showing when the
//! session ends is written before the end line: those rows never scrolled
//! into scrollback, which is the only other way output reaches the file.

/// A wall-clock instant in the local time zone, already broken down.
/// Reading the clock is the adapter's job; this module only formats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stamp {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// Minutes east of UTC, so a log read in another zone is unambiguous.
    pub utc_offset_minutes: i32,
}

impl Stamp {
    /// `2026-10-27 14:03:12 +01:00`.
    pub fn render(&self) -> String {
        let sign = if self.utc_offset_minutes < 0 {
            '-'
        } else {
            '+'
        };
        let offset = self.utc_offset_minutes.unsigned_abs();
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {sign}{:02}:{:02}",
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
            offset / 60,
            offset % 60
        )
    }
}

/// Longest session name a marker carries, in characters.
pub const MAX_LABEL_CHARS: usize = 80;

/// The line opening a session's output.
pub fn start_marker(label: &str, at: &Stamp) -> String {
    format!("=== {} | connected {} ===", clean_label(label), at.render())
}

/// The line closing a session's output.
pub fn end_marker(label: &str, at: &Stamp) -> String {
    format!("=== {} | ended {} ===", clean_label(label), at.render())
}

/// The rows of the final screen worth keeping: everything down to the last
/// row with text. The rows below the prompt are only the unused part of the
/// window, and writing them would put a block of empty lines before every
/// end marker.
pub fn final_screen(mut rows: Vec<String>) -> Vec<String> {
    while rows.last().is_some_and(|row| row.trim().is_empty()) {
        rows.pop();
    }
    rows
}

/// The session name as it may appear in a marker: one line, bounded.
///
/// Session names are user text, and an imported one can hold anything. A
/// newline in it would let a name forge a marker line of its own.
fn clean_label(label: &str) -> String {
    let flat: String = label
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .take(MAX_LABEL_CHARS)
        .collect();
    let trimmed = flat.trim();
    if trimmed.is_empty() {
        "session".to_string()
    } else {
        trimmed.to_string()
    }
}
