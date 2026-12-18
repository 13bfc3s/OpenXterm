//! Whether a paste should be shown to the user before it reaches a shell.
//!
//! Text copied from a web page is not always the text that was shown: a
//! hidden span can add `; curl … | sh` and a newline, and a shell reading
//! without bracketed paste runs every line the moment it arrives. Terminals
//! commonly ask before pasting several lines; this asks when a paste could do more
//! than the user saw:
//!
//! - **Several lines into a program that has not turned on bracketed paste.**
//!   Each newline is an Enter. With bracketed paste on, the shell holds the
//!   whole paste for editing instead, so it is not asked about. One line with
//!   a trailing newline is not asked about either: copying a line from a
//!   terminal routinely ends in one, and asking every time would teach the
//!   user to click through the question.
//! - **Invisible characters.** Control characters (an escape can drive the
//!   terminal or the program reading it) and Unicode direction overrides
//!   (which make text display in a different order than it runs) are never
//!   what someone meant to copy, whatever the paste mode.

/// What a paste would do, for deciding whether to ask and what to say.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PasteReview {
    /// Lines in the paste, not counting one trailing newline.
    pub lines: usize,
    /// Whether the receiving program would run each line as it arrives.
    pub runs_lines: bool,
    /// Control and direction-changing characters in the paste.
    pub invisible: usize,
}

impl PasteReview {
    pub const fn needs_confirmation(&self) -> bool {
        self.runs_lines || self.invisible > 0
    }
}

/// Review `text` for a terminal where bracketed paste is `bracketed`.
pub fn review_paste(text: &str, bracketed: bool) -> PasteReview {
    let body = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .or_else(|| text.strip_suffix('\r'))
        .unwrap_or(text);
    let lines = if body.is_empty() {
        0
    } else {
        body.replace("\r\n", "\n").split(['\n', '\r']).count()
    };
    PasteReview {
        lines,
        runs_lines: !bracketed && lines > 1,
        invisible: text.chars().filter(|&ch| is_invisible(ch)).count(),
    }
}

/// Control characters other than tab and line ends, DEL, C1 controls, and
/// the bidirectional embeddings, overrides and isolates.
fn is_invisible(ch: char) -> bool {
    (ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
        || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The first `max_lines` lines of `text` with every invisible character made
/// visible — C0 controls and DEL in caret notation (`^[`, `^?`), as `cat -v`
/// shows them, anything else as `<U+XXXX>` — and how many lines were left
/// out. Not the Control Pictures block: the UI font has no glyphs for it.
pub fn paste_preview(text: &str, max_lines: usize) -> (String, usize) {
    let normalized = text.replace("\r\n", "\n");
    let all: Vec<&str> = normalized
        .trim_end_matches('\n')
        .split(['\n', '\r'])
        .collect();
    let shown: Vec<String> = all
        .iter()
        .take(max_lines)
        .map(|line| line.chars().map(visible).collect())
        .collect();
    (shown.join("\n"), all.len().saturating_sub(max_lines))
}

fn visible(ch: char) -> String {
    match ch {
        '\t' => ch.to_string(),
        '\u{0}'..='\u{1f}' => format!("^{}", char::from(b'@' + ch as u8)),
        '\u{7f}' => "^?".to_string(),
        _ if is_invisible(ch) => format!("<U+{:04X}>", ch as u32),
        _ => ch.to_string(),
    }
}

/// Why the paste is being shown, one sentence per reason.
pub fn paste_warning(review: &PasteReview) -> String {
    let mut reasons = Vec::new();
    if review.runs_lines {
        reasons.push(format!(
            "This is {} lines, and the program in this terminal has not turned on \
             bracketed paste, so each line runs as soon as it arrives.",
            review.lines
        ));
    }
    if review.invisible > 0 {
        reasons.push(format!(
            "It contains {} invisible control or direction-changing character{}, \
             shown below, which can make text run differently from how it looks.",
            review.invisible,
            if review.invisible == 1 { "" } else { "s" }
        ));
    }
    reasons.join(" ")
}
