//! Untrusted input must not exhaust the process. Everything a terminal
//! shows and everything a server lists comes from the other end of a
//! connection; each test here sends something hostile and checks that what
//! is kept stays within a stated bound and that the terminal still works
//! afterwards. See docs/performance/performance-budgets.md.

use openxterm::term_screen::{OscGuard, TerminalBuffer, DEFAULT_SCROLLBACK, MAX_OSC_BYTES};

const COLS: usize = 200;
const ROWS: usize = 50;

fn feed_repeated(buffer: &mut TerminalBuffer, prefix: &[u8], byte: u8, count: usize) {
    buffer.feed(prefix);
    let chunk = vec![byte; 64 * 1024];
    let mut left = count;
    while left > 0 {
        let take = left.min(chunk.len());
        buffer.feed(&chunk[..take]);
        left -= take;
    }
}

/// Still a working terminal: plain text after the attack lands where it
/// should.
fn still_prints(buffer: &mut TerminalBuffer) {
    buffer.feed(b"\x1b[2J\x1b[H");
    buffer.feed(b"ok after");
    assert_eq!(buffer.screen().screen_lines()[0], "ok after");
}

#[test]
fn an_endless_line_keeps_no_more_than_the_scrollback_allows() {
    let mut buffer = TerminalBuffer::new(COLS, ROWS);
    // 8 MB with no newline: it wraps, and wrapped rows scroll off.
    feed_repeated(&mut buffer, b"", b'a', 8 * 1024 * 1024);
    assert!(buffer.screen().line_count() <= DEFAULT_SCROLLBACK + ROWS);
    still_prints(&mut buffer);
}

#[test]
fn a_flood_of_combining_marks_stays_on_one_cell_with_a_bounded_stack() {
    let mut buffer = TerminalBuffer::new(COLS, ROWS);
    let mut text = String::from("a");
    text.extend(std::iter::repeat_n('\u{301}', 200_000));
    text.push('b');
    buffer.feed(text.as_bytes());
    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(
        cells[0].combining_marks().count(),
        openxterm::term_screen::MAX_COMBINING_MARKS
    );
    assert_eq!(cells[1].character, 'b');
    assert_eq!(buffer.screen().cursor(), (0, 2));
}

#[test]
fn a_giant_title_is_cut_to_the_osc_bound() {
    let mut buffer = TerminalBuffer::new(COLS, ROWS);
    feed_repeated(&mut buffer, b"\x1b]0;", b'x', 5 * 1024 * 1024);
    buffer.feed(b"\x07");
    let title = buffer.screen().title().unwrap_or_default().len();
    assert!(
        title > 0 && title <= MAX_OSC_BYTES,
        "title is {title} bytes"
    );
    still_prints(&mut buffer);
}

#[test]
fn an_osc_that_never_ends_passes_no_more_than_the_bound_to_the_parser() {
    // The parser buffers an OSC until it ends; the guard is what keeps that
    // buffer bounded when it never does.
    let mut guard = OscGuard::default();
    let opened = b"\x1b]2;".iter().filter(|byte| guard.admit(**byte)).count();
    assert_eq!(opened, 4);
    let admitted = (0..20 * 1024 * 1024).filter(|_| guard.admit(b'x')).count();
    // The bound covers the whole string, its "2;" included.
    assert_eq!(admitted + 2, MAX_OSC_BYTES);
    // The terminator always passes, so the string still ends.
    assert!(guard.admit(0x07));
    // And a fresh OSC gets the full allowance again.
    for byte in b"\x1b]2;" {
        assert!(guard.admit(*byte));
    }
    assert!((0..MAX_OSC_BYTES - 2).all(|_| guard.admit(b'y')));
    assert!(!guard.admit(b'y'));
}

#[test]
fn ordinary_output_is_never_held_back_by_the_osc_guard() {
    let mut guard = OscGuard::default();
    let normal = b"\x1b[1;31mred\x1b[0m plain \x1b]0;title\x07 more \x1b]7;file://h/p\x1b\\";
    assert!(normal.iter().all(|byte| guard.admit(*byte)));
    // Output after a capped OSC flows again.
    for byte in b"\x1b]0;" {
        guard.admit(*byte);
    }
    for _ in 0..MAX_OSC_BYTES + 10 {
        guard.admit(b'z');
    }
    guard.admit(0x07);
    assert!(b"after".iter().all(|byte| guard.admit(*byte)));
}

#[test]
fn an_oversized_clipboard_write_is_refused() {
    let mut buffer = TerminalBuffer::new(COLS, ROWS);
    buffer.screen_mut().set_osc52_write_allowed(true);
    feed_repeated(&mut buffer, b"\x1b]52;c;", b'Q', 2 * 1024 * 1024);
    buffer.feed(b"\x07");
    assert_eq!(buffer.screen_mut().take_clipboard(), None);
    still_prints(&mut buffer);
}

#[test]
fn a_csi_with_a_hundred_thousand_parameters_does_nothing_harmful() {
    let mut buffer = TerminalBuffer::new(COLS, ROWS);
    let mut sequence = b"\x1b[".to_vec();
    for _ in 0..100_000 {
        sequence.extend_from_slice(b"1;");
    }
    sequence.extend_from_slice(b"31m");
    buffer.feed(&sequence);
    still_prints(&mut buffer);
}

#[test]
fn oversized_sftp_output_is_kept_to_the_bound_and_flagged() {
    use openxterm::sftp::read_bounded;
    let data = vec![b'l'; 1_000_000];
    let (kept, dropped) = read_bounded(std::io::Cursor::new(&data), 4096);
    assert_eq!(kept.len(), 4096);
    assert!(dropped);
    let (kept, dropped) = read_bounded(std::io::Cursor::new(&data[..4096]), 4096);
    assert_eq!(kept.len(), 4096);
    assert!(!dropped, "exactly the bound is not over it");
    // A file name is any bytes: invalid UTF-8 is replaced, not refused.
    let (kept, _) = read_bounded(std::io::Cursor::new(b"name\xff\n".to_vec()), 64);
    assert_eq!(kept, "name\u{fffd}\n");
}

#[test]
fn a_remote_name_with_control_characters_cannot_reach_a_command_or_the_screen() {
    use openxterm::sftp::{parse_sftp_long_listing, RemotePath};
    let listing = "drwxr-xr-x    2 u g 4096 Jan  1 00:00 /home/u/.\n\
                   -rw-r--r--    1 u g    1 Jan  1 00:00 /home/u/ok.txt\n\
                   -rw-r--r--    1 u g    1 Jan  1 00:00 /home/u/evil\x1b[2Jname\n";
    let entries = parse_sftp_long_listing(RemotePath::new("/home/u").unwrap(), listing)
        .expect("one bad name must not fail the listing");
    // The hostile name is left out; the rest of the folder still lists.
    assert_eq!(entries.len(), 1);
    for entry in &entries {
        let path = entry.path.as_str();
        assert!(!path.chars().any(char::is_control), "{path:?}");
        assert!(!entry.display_name().chars().any(char::is_control));
    }
    assert!(entries
        .iter()
        .any(|entry| entry.path.file_name() == "ok.txt"));
    // And a path that holds one is refused outright, so it can never be
    // written into an sftp batch.
    assert!(RemotePath::new("/home/u/evil\nrm -rf").is_err());
}
