//! Invalid UTF-8 in terminal output: each broken sequence shows one U+FFFD
//! and nothing after it is lost (seen live: vim in a non-UTF-8 locale wrote
//! raw Latin-1, and the escape after each such byte came out as text).

use openxterm::term_screen::{TerminalBuffer, Utf8Repair};

fn line(bytes: &[u8]) -> (String, TerminalBuffer) {
    let mut buffer = TerminalBuffer::new(40, 2);
    buffer.feed(bytes);
    let text = buffer.screen().all_lines()[0].clone();
    (text, buffer)
}

#[test]
fn an_escape_after_a_broken_sequence_still_takes_effect() {
    let (text, buffer) = line(b"a\xe2\x1b[34mX\x1b[mb");
    assert_eq!(text, "a\u{fffd}Xb");
    let row = &buffer.screen().styled_lines()[0];
    let x = row
        .iter()
        .find(|cell| cell.character == 'X')
        .expect("X drawn");
    assert!(
        x.style.fg.is_some(),
        "the SGR after the bad byte must still apply"
    );
    // Truncated three-byte sequence too.
    assert_eq!(line(b"a\xe2\x84\x1b[34mX\x1b[mb").0, "a\u{fffd}Xb");
}

#[test]
fn a_character_after_a_broken_sequence_is_not_lost() {
    assert_eq!(line(b"a\xe2Xb").0, "a\u{fffd}Xb");
    // A new valid sequence right after a broken one.
    assert_eq!(line("a\u{e9}".as_bytes()).0, "a\u{e9}");
    assert_eq!(line(b"a\xe2\xc3\xa9b").0, "a\u{fffd}\u{e9}b");
}

#[test]
fn stray_and_impossible_bytes_show_as_replacements() {
    assert_eq!(line(b"a\x84b").0, "a\u{fffd}b");
    assert_eq!(line(b"a\xc0\xafb").0, "a\u{fffd}\u{fffd}b");
    assert_eq!(line(b"a\xffb").0, "a\u{fffd}b");
    // Overlong (E0 80 80) and a surrogate (ED A0 80) are caught at their
    // second byte; the rest are stray continuations.
    assert_eq!(line(b"a\xe0\x80\x80b").0, "a\u{fffd}\u{fffd}\u{fffd}b");
    assert_eq!(line(b"a\xed\xa0\x80b").0, "a\u{fffd}\u{fffd}\u{fffd}b");
}

#[test]
fn valid_text_split_across_reads_is_untouched() {
    let text = "café 中文 \u{1F468}\u{200D}\u{1F469}";
    let bytes = text.as_bytes();
    for split in 0..=bytes.len() {
        let mut buffer = TerminalBuffer::new(40, 2);
        buffer.feed(&bytes[..split]);
        buffer.feed(&bytes[split..]);
        let row = buffer.screen().all_lines()[0].clone();
        assert_eq!(row, text, "split at {split}");
    }
}

/// The parser loses the character after one that reaches it in two parts
/// (alacritty/vte#159), so it must never see a part.
#[test]
fn text_arriving_a_byte_at_a_time_is_untouched() {
    let text = "éa中b\u{1F600}c é中\u{1F600} ─│┐";
    let mut buffer = TerminalBuffer::new(40, 2);
    for byte in text.as_bytes() {
        buffer.feed(std::slice::from_ref(byte));
    }
    assert_eq!(buffer.screen().all_lines()[0], text);

    // And where a long read is cut into pieces, wherever that falls.
    for shift in 0..4 {
        let long = format!("{}{}", "x".repeat(shift), "é中\u{1F600}a".repeat(3000));
        let mut buffer = TerminalBuffer::new(50_000, 2);
        buffer.feed(long.as_bytes());
        assert_eq!(buffer.screen().all_lines()[0], long, "shift {shift}");
    }
}

#[test]
fn the_repair_passes_valid_bytes_through_unchanged() {
    let mut repair = Utf8Repair::default();
    let mut out = Vec::new();
    for &byte in "ok é 中 \u{1F600}\x1b[m".as_bytes() {
        repair.push(byte, |b| out.push(b));
    }
    assert_eq!(out, "ok é 中 \u{1F600}\x1b[m".as_bytes());
}
