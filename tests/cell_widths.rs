//! Release evidence for how many columns each kind of character takes.
//!
//! Shells, editors and pagers place the cursor by `wcwidth`; if the terminal
//! drew a character wider or narrower than that, every later column on the
//! line would be off. The grid takes its widths from `unicode-width`, and
//! this table pins what the release ships with, measured the way a program
//! sees it: how far the cursor moves. A dependency update that changes any
//! of these fails here, in review, rather than as misdrawn lines in a user's
//! editor. Run in the release check (docs/development/release-process.md).

use openxterm::term_screen::TerminalBuffer;

/// (what it is, the text, columns the cursor moves). Each must also read
/// back from the screen exactly as it was sent.
const WIDTHS: &[(&str, &str, usize)] = &[
    ("ASCII letter", "a", 1),
    ("Latin-1 letter", "é", 1),
    ("decomposed accent", "e\u{301}", 1),
    ("three stacked marks", "a\u{301}\u{302}\u{303}", 1),
    ("Greek", "λ", 1),
    ("Cyrillic", "ж", 1),
    ("box drawing", "─", 1),
    ("CJK ideograph", "中", 2),
    ("CJK with a mark", "中\u{301}", 2),
    ("Hiragana", "あ", 2),
    ("Hangul syllable", "가", 2),
    ("Hangul conjoining jamo", "\u{1100}\u{1161}", 2),
    ("fullwidth Latin", "Ａ", 2),
    ("emoji", "😀", 2),
    ("emoji with skin tone", "👍🏽", 4),
    ("ZWJ family", "👨\u{200d}👩\u{200d}👧", 6),
    ("flag", "\u{1f1fa}\u{1f1f8}", 2),
    ("text heart with VS16", "\u{2764}\u{fe0f}", 1),
    ("zero-width space", "x\u{200b}y", 2),
];

#[test]
fn every_kind_of_character_takes_its_pinned_width_and_reads_back_unchanged() {
    let mut failures = Vec::new();
    for (what, text, columns) in WIDTHS {
        let mut buffer = TerminalBuffer::new(40, 1);
        buffer.feed(text.as_bytes());
        let moved = buffer.screen().cursor().1;
        if moved != *columns {
            failures.push(format!(
                "{what} {text:?}: {moved} columns, pinned {columns}"
            ));
        }
        let back = &buffer.screen().screen_lines()[0];
        if back != text {
            failures.push(format!("{what} {text:?}: read back as {back:?}"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
