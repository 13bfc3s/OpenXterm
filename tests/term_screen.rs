use openxterm::term_screen::{
    parse_osc7_cwd, ReportedCwd, TerminalBuffer, MAX_COMBINING_MARKS, MAX_OSC52_DECODED_BYTES,
    MAX_OSC7_BYTES,
};

fn feed(buffer: &mut TerminalBuffer, text: &str) {
    buffer.feed(text.as_bytes());
}

#[test]
fn plain_text_with_crlf_fills_rows() {
    let mut buffer = TerminalBuffer::new(20, 4);
    feed(&mut buffer, "hello\r\nworld");

    let lines = buffer.screen().screen_lines();
    assert_eq!(lines[0], "hello");
    assert_eq!(lines[1], "world");
    assert_eq!(buffer.screen().cursor(), (1, 5));
}

#[test]
fn long_lines_wrap_at_the_column_limit() {
    let mut buffer = TerminalBuffer::new(5, 3);
    feed(&mut buffer, "abcdefgh");

    let lines = buffer.screen().screen_lines();
    assert_eq!(lines[0], "abcde");
    assert_eq!(lines[1], "fgh");
}

#[test]
fn scrolling_past_the_bottom_moves_lines_into_scrollback() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "one\r\ntwo\r\nthree");

    assert_eq!(buffer.screen().screen_lines(), vec!["two", "three"]);
    assert_eq!(buffer.screen().all_lines(), vec!["one", "two", "three"]);
}

#[test]
fn carriage_return_and_backspace_overwrite_in_place() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "abc\rX");
    assert_eq!(buffer.screen().screen_lines()[0], "Xbc");

    feed(&mut buffer, "\x08Y");
    assert_eq!(buffer.screen().screen_lines()[0], "Ybc");
}

#[test]
fn cursor_positioning_and_erase_sequences_work() {
    let mut buffer = TerminalBuffer::new(10, 3);
    feed(&mut buffer, "aaaaa\r\nbbbbb\r\nccccc");

    // Move to row 2, col 3 and clear to end of line.
    feed(&mut buffer, "\x1b[2;3H\x1b[K");
    assert_eq!(buffer.screen().screen_lines()[1], "bb");

    // Clear the whole screen.
    feed(&mut buffer, "\x1b[2J");
    assert!(buffer
        .screen()
        .screen_lines()
        .iter()
        .all(|line| line.is_empty()));

    // Home the cursor and write again.
    feed(&mut buffer, "\x1b[Hnew");
    assert_eq!(buffer.screen().screen_lines()[0], "new");
}

#[test]
fn sgr_color_sequences_do_not_corrupt_plain_text() {
    let mut buffer = TerminalBuffer::new(20, 2);
    feed(&mut buffer, "\x1b[1;32mgreen\x1b[0m plain");
    assert_eq!(buffer.screen().screen_lines()[0], "green plain");
}

#[test]
fn osc_sequence_sets_window_title() {
    let mut buffer = TerminalBuffer::new(20, 2);
    feed(&mut buffer, "\x1b]0;my-title\x07text");
    assert_eq!(buffer.screen().title(), Some("my-title"));
    assert_eq!(buffer.screen().screen_lines()[0], "text");
}

#[test]
fn resize_preserves_content_and_clamps_cursor() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "one\r\ntwo\r\nthree\r\nfour");

    buffer.screen_mut().resize(10, 2);
    assert_eq!(buffer.screen().screen_lines(), vec!["three", "four"]);
    assert_eq!(
        buffer.screen().all_lines(),
        vec!["one", "two", "three", "four"]
    );

    let (row, col) = buffer.screen().cursor();
    assert!(row < 2);
    assert!(col < 10);
}

/// The resize that duplicated a line. A shell sitting at a prompt with an
/// empty screen under it had that prompt pushed into scrollback to make room
/// for blank rows nothing was using, and then redrew it live on `SIGWINCH` —
/// so the prompt was in history and on screen at once. Every divider drag and
/// every tab bound into a pane did this, once per frame of the drag.
#[test]
fn shrinking_gives_back_unused_rows_before_it_scrolls_content_into_history() {
    let mut buffer = TerminalBuffer::new(10, 8);
    feed(&mut buffer, "$ ");

    buffer.screen_mut().resize(10, 3);

    assert_eq!(buffer.screen().cursor(), (0, 2), "the cursor keeps its row");
    assert_eq!(
        buffer.screen().line_count(),
        3,
        "an empty screen has nothing worth sending to scrollback"
    );
    assert_eq!(buffer.screen().all_lines(), vec!["$", "", ""]);
}

/// Shrinking and growing back is what a divider drag is, a frame at a time.
/// It has to land exactly where it started, or the drag leaves a trail.
#[test]
fn a_shrink_and_a_regrow_leave_an_idle_screen_exactly_as_it_was() {
    let mut buffer = TerminalBuffer::new(20, 24);
    feed(&mut buffer, "user@host:~$ ");
    let before = buffer.screen().all_lines();
    let cursor = buffer.screen().cursor();

    for rows in [18, 12, 7, 5, 9, 16, 24] {
        buffer.screen_mut().resize(20, rows);
    }

    assert_eq!(buffer.screen().all_lines(), before);
    assert_eq!(buffer.screen().cursor(), cursor);
}

/// Content still scrolls off the top when the screen genuinely cannot hold it:
/// the rule is "give back what is unused", not "never scroll".
#[test]
fn shrinking_a_full_screen_still_scrolls_the_oldest_rows_into_history() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "one\r\ntwo\r\nthree\r\nfour");

    buffer.screen_mut().resize(10, 2);

    assert_eq!(buffer.screen().screen_lines(), vec!["three", "four"]);
    assert_eq!(
        buffer.screen().all_lines(),
        vec!["one", "two", "three", "four"],
        "the rows that no longer fit are kept, not dropped"
    );
}

/// The cursor's own row is never the one given back, however blank the rows
/// below it are: shrinking to a single row has to leave the shell writing
/// where it was.
#[test]
fn shrinking_never_gives_back_the_row_the_cursor_is_on() {
    let mut buffer = TerminalBuffer::new(10, 6);
    feed(&mut buffer, "one\r\ntwo\r\n");

    buffer.screen_mut().resize(10, 1);

    let (row, _) = buffer.screen().cursor();
    assert_eq!(row, 0);
    assert_eq!(buffer.screen().screen_lines(), vec![""]);
    assert_eq!(
        buffer.screen().all_lines(),
        vec!["one", "two", ""],
        "the two written rows went to history rather than being discarded"
    );
}

#[test]
fn tab_advances_to_the_next_tab_stop() {
    let mut buffer = TerminalBuffer::new(20, 2);
    feed(&mut buffer, "ab\tc");
    assert_eq!(buffer.screen().screen_lines()[0], "ab      c");
}

#[test]
fn sgr_sequences_set_cell_colors_and_attributes() {
    use openxterm::term_screen::TermColor;

    let mut buffer = TerminalBuffer::new(20, 2);
    feed(&mut buffer, "\x1b[1;31mred\x1b[0m plain");

    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells[0].character, 'r');
    assert_eq!(cells[0].style.fg, Some(TermColor::Indexed(1)));
    assert!(cells[0].style.bold);

    // After reset, the pen returns to defaults.
    let plain = cells.last().expect("has cells");
    assert_eq!(plain.style.fg, None);
    assert!(!plain.style.bold);
}

#[test]
fn sgr_extended_colors_parse_256_and_truecolor() {
    use openxterm::term_screen::TermColor;

    let mut buffer = TerminalBuffer::new(30, 2);
    feed(&mut buffer, "\x1b[38;5;196ma\x1b[48;2;10;20;30mb");

    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells[0].style.fg, Some(TermColor::Indexed(196)));
    assert_eq!(cells[1].style.fg, Some(TermColor::Indexed(196)));
    assert_eq!(cells[1].style.bg, Some(TermColor::Rgb(10, 20, 30)));
}

#[test]
fn sgr_bright_underline_and_inverse_attributes_apply() {
    use openxterm::term_screen::TermColor;

    let mut buffer = TerminalBuffer::new(20, 2);
    feed(&mut buffer, "\x1b[94;4;7mx");

    let cell = buffer.screen().styled_lines()[0][0];
    assert_eq!(cell.style.fg, Some(TermColor::Indexed(12)));
    assert!(cell.style.underline);
    assert!(cell.style.inverse);
}

#[test]
fn indexed_palette_maps_cube_and_grayscale_entries() {
    use openxterm::term_screen::indexed_to_rgb;

    assert_eq!(indexed_to_rgb(15), (255, 255, 255));
    // 16 is the start of the color cube: pure black.
    assert_eq!(indexed_to_rgb(16), (0, 0, 0));
    // 196 = 16 + 5*36: pure red in the cube.
    assert_eq!(indexed_to_rgb(196), (255, 0, 0));
    // Grayscale ramp.
    assert_eq!(indexed_to_rgb(232), (8, 8, 8));
    assert_eq!(indexed_to_rgb(255), (238, 238, 238));
}

#[test]
fn sgr_colon_form_extended_colors_parse_without_leaking_subparams() {
    use openxterm::term_screen::TermColor;

    let mut buffer = TerminalBuffer::new(30, 2);
    // Colon form with the empty colorspace slot: 38:2::R:G:B.
    feed(&mut buffer, "\x1b[1m\x1b[38:2::255:100:0mx");

    let cell = buffer.screen().styled_lines()[0][0];
    assert_eq!(cell.style.fg, Some(TermColor::Rgb(255, 100, 0)));
    // The trailing subparams must not be replayed as SGR 0 (reset).
    assert!(cell.style.bold);

    // Colon form without the colorspace slot, and colon-form 256-color.
    feed(&mut buffer, "\x1b[38:2:1:2:3my\x1b[48:5:196mz");
    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells[1].style.fg, Some(TermColor::Rgb(1, 2, 3)));
    assert_eq!(cells[2].style.bg, Some(TermColor::Indexed(196)));
}

#[test]
fn sgr_underline_style_subparam_does_not_toggle_other_attributes() {
    let mut buffer = TerminalBuffer::new(20, 2);
    // 4:3 (curly underline) must enable underline without enabling italic.
    feed(&mut buffer, "\x1b[4:3mx");

    let cell = buffer.screen().styled_lines()[0][0];
    assert!(cell.style.underline);
    assert!(!cell.style.italic);

    // 4:0 turns underline back off.
    feed(&mut buffer, "\x1b[4:0my");
    let cell = buffer.screen().styled_lines()[0][1];
    assert!(!cell.style.underline);
}

#[test]
fn erase_to_end_of_line_clears_last_column_in_deferred_wrap_state() {
    let mut buffer = TerminalBuffer::new(5, 3);
    // Fill the row exactly; the cursor is now in the wrap-pending state.
    feed(&mut buffer, "12345\x1b[K");

    assert_eq!(buffer.screen().screen_lines()[0], "1234");
}

#[test]
fn erase_operations_fill_with_current_background_color() {
    use openxterm::term_screen::TermColor;

    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "abc\x1b[44m\x1b[2J");

    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells.len(), 10, "cleared cells keep the blue background");
    assert!(cells
        .iter()
        .all(|cell| cell.style.bg == Some(TermColor::Indexed(4)) && cell.character == ' '));
}

#[test]
fn alternate_screen_restores_primary_content_and_skips_scrollback() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "one\r\ntwo");

    // Enter the alternate screen: it starts cleared.
    feed(&mut buffer, "\x1b[?1049h");
    assert_eq!(buffer.screen().screen_lines(), vec!["", ""]);

    // Full-screen app output scrolls without polluting scrollback.
    feed(&mut buffer, "alt1\r\nalt2\r\nalt3");
    assert_eq!(buffer.screen().screen_lines(), vec!["alt2", "alt3"]);
    assert_eq!(buffer.screen().all_lines(), vec!["alt2", "alt3"]);

    // Leaving restores the primary screen and cursor.
    feed(&mut buffer, "\x1b[?1049l");
    assert_eq!(buffer.screen().screen_lines(), vec!["one", "two"]);
    assert_eq!(buffer.screen().cursor(), (1, 3));
}

#[test]
fn alternate_screen_restore_adapts_to_a_resize() {
    let mut buffer = TerminalBuffer::new(10, 3);
    feed(&mut buffer, "abc\x1b[?1049h");

    buffer.screen_mut().resize(4, 2);
    feed(&mut buffer, "\x1b[?1049l");

    let lines = buffer.screen().screen_lines();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "abc");
    let (row, col) = buffer.screen().cursor();
    assert!(row < 2 && col < 4);
}

#[test]
fn scroll_region_confines_newline_scrolling() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "top\r\naaa\r\nbbb\r\nbot");

    // Margins around rows 2-3 (1-based), then scroll from the bottom margin.
    feed(&mut buffer, "\x1b[2;3r\x1b[3;1Hccc\r\nddd");

    let lines = buffer.screen().screen_lines();
    assert_eq!(lines, vec!["top", "ccc", "ddd", "bot"]);
    // Region scrolling must not leak rows into scrollback.
    assert_eq!(buffer.screen().all_lines(), lines);
}

#[test]
fn reverse_index_scrolls_region_down_at_top_margin() {
    let mut buffer = TerminalBuffer::new(10, 3);
    feed(&mut buffer, "one\r\ntwo\r\nthree");

    // At the top of the full screen, ESC M inserts a blank line on top.
    feed(&mut buffer, "\x1b[1;1H\x1bMnew");

    let lines = buffer.screen().screen_lines();
    assert_eq!(lines, vec!["new", "one", "two"]);
}

#[test]
fn insert_and_delete_lines_shift_rows_within_the_screen() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "one\r\ntwo\r\nthree\r\nfour");

    // Insert one line at row 2: rows below shift down, last row drops.
    feed(&mut buffer, "\x1b[2;1H\x1b[L");
    assert_eq!(
        buffer.screen().screen_lines(),
        vec!["one", "", "two", "three"]
    );

    // Delete it again: rows shift back up, blank fills the bottom.
    feed(&mut buffer, "\x1b[2;1H\x1b[M");
    assert_eq!(
        buffer.screen().screen_lines(),
        vec!["one", "two", "three", ""]
    );
    assert_eq!(buffer.screen().all_lines(), buffer.screen().screen_lines());
}

#[test]
fn insert_delete_and_erase_characters_edit_within_a_line() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "abcdef");

    // Insert two blanks at column 3: tail shifts right.
    feed(&mut buffer, "\x1b[1;3H\x1b[2@");
    assert_eq!(buffer.screen().screen_lines()[0], "ab  cdef");

    // Delete the two blanks again: tail shifts back left.
    feed(&mut buffer, "\x1b[2P");
    assert_eq!(buffer.screen().screen_lines()[0], "abcdef");

    // Erase three characters in place: no shifting.
    feed(&mut buffer, "\x1b[3X");
    assert_eq!(buffer.screen().screen_lines()[0], "ab   f");
}

#[test]
fn cursor_save_restore_and_vertical_position_absolute() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "one\r\ntwo");

    // DECSC at (1,3), move away, DECRC returns.
    feed(&mut buffer, "\x1b7\x1b[4;1H");
    assert_eq!(buffer.screen().cursor(), (3, 0));
    feed(&mut buffer, "\x1b8");
    assert_eq!(buffer.screen().cursor(), (1, 3));

    // VPA moves to row 3 keeping the column.
    feed(&mut buffer, "\x1b[3d");
    assert_eq!(buffer.screen().cursor(), (2, 3));
}

#[test]
fn cursor_visibility_tracks_dectcem_mode() {
    let mut buffer = TerminalBuffer::new(10, 2);
    assert!(buffer.screen().cursor_visible());

    feed(&mut buffer, "\x1b[?25l");
    assert!(!buffer.screen().cursor_visible());

    feed(&mut buffer, "\x1b[?25h");
    assert!(buffer.screen().cursor_visible());
}

#[test]
fn cursor_in_all_lines_accounts_for_scrollback() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "one\r\ntwo\r\nthree\r\nfour");

    // Two lines scrolled into scrollback; cursor is on the last live row.
    assert_eq!(buffer.screen().cursor_in_all_lines(), (3, 4));
}

#[test]
fn bracketed_paste_mode_tracks_private_mode_2004() {
    let mut buffer = TerminalBuffer::new(10, 2);
    assert!(!buffer.screen().bracketed_paste());

    feed(&mut buffer, "\x1b[?2004h");
    assert!(buffer.screen().bracketed_paste());

    feed(&mut buffer, "\x1b[?2004l");
    assert!(!buffer.screen().bracketed_paste());
}

#[test]
fn cursor_position_and_device_attribute_queries_queue_replies() {
    let mut buffer = TerminalBuffer::new(20, 5);
    feed(&mut buffer, "ab\r\ncd");

    // DSR 6: cursor position report, 1-based row;col.
    feed(&mut buffer, "\x1b[6n");
    assert_eq!(buffer.screen_mut().take_responses(), b"\x1b[2;3R".to_vec());
    // Replies are drained exactly once.
    assert!(buffer.screen_mut().take_responses().is_empty());

    // DSR 5: terminal OK status.
    feed(&mut buffer, "\x1b[5n");
    assert_eq!(buffer.screen_mut().take_responses(), b"\x1b[0n".to_vec());

    // Primary DA: identify as a VT220-class terminal.
    feed(&mut buffer, "\x1b[c");
    assert_eq!(
        buffer.screen_mut().take_responses(),
        b"\x1b[?62;22c".to_vec()
    );
}

#[test]
fn mouse_reporting_modes_track_private_mode_switches() {
    use openxterm::term_screen::MouseMode;

    let mut buffer = TerminalBuffer::new(10, 2);
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Off);
    assert!(!buffer.screen().sgr_mouse());

    feed(&mut buffer, "\x1b[?1002h\x1b[?1006h");
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Drag);
    assert!(buffer.screen().sgr_mouse());

    feed(&mut buffer, "\x1b[?1006l\x1b[?1002l");
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Off);
    assert!(!buffer.screen().sgr_mouse());
}

#[test]
fn mouse_events_encode_in_sgr_and_x10_forms() {
    use openxterm::term_screen::encode_mouse_event;

    // SGR: 1-based coordinates, M press / m release.
    assert_eq!(
        encode_mouse_event(0, 4, 9, true, true),
        b"\x1b[<0;5;10M".to_vec()
    );
    assert_eq!(
        encode_mouse_event(0, 4, 9, false, true),
        b"\x1b[<0;5;10m".to_vec()
    );
    assert_eq!(
        encode_mouse_event(65, 0, 0, true, true),
        b"\x1b[<65;1;1M".to_vec()
    );

    // X10: byte-encoded, release collapses to button 3.
    assert_eq!(
        encode_mouse_event(0, 4, 9, true, false),
        vec![0x1b, b'[', b'M', 32, 37, 42]
    );
    assert_eq!(
        encode_mouse_event(2, 4, 9, false, false),
        vec![0x1b, b'[', b'M', 35, 37, 42]
    );
}

#[test]
fn dec_line_drawing_charset_maps_box_characters() {
    let mut buffer = TerminalBuffer::new(10, 3);

    // tmux/vim draw borders with ESC(0 ... lqqk ... ESC(B.
    feed(&mut buffer, "\x1b(0lqqk\x1b(B ok");
    assert_eq!(buffer.screen().screen_lines()[0], "┌──┐ ok");

    // SO/SI switch to a G1 graphics charset and back.
    feed(&mut buffer, "\r\n\x1b)0\x0ex\x0fx");
    assert_eq!(buffer.screen().screen_lines()[1], "│x");
}

#[test]
fn osc_52_sets_clipboard_and_ignores_read_queries() {
    let mut buffer = TerminalBuffer::new(10, 2);
    buffer.screen_mut().set_osc52_write_allowed(true);
    // base64("hello") = aGVsbG8=
    feed(&mut buffer, "\x1b]52;c;aGVsbG8=\x07");
    assert_eq!(
        buffer.screen_mut().take_clipboard(),
        Some("hello".to_string())
    );
    // Drained exactly once.
    assert_eq!(buffer.screen_mut().take_clipboard(), None);

    // A read query must not surface anything (and must not be answered).
    feed(&mut buffer, "\x1b]52;c;?\x07");
    assert_eq!(buffer.screen_mut().take_clipboard(), None);
    assert!(buffer.screen_mut().take_responses().is_empty());

    // Invalid base64 is ignored.
    feed(&mut buffer, "\x1b]52;c;!!!\x07");
    assert_eq!(buffer.screen_mut().take_clipboard(), None);
}

#[test]
fn osc_52_discards_writes_generated_while_policy_denies_them() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "\x1b]52;c;YmFja2dyb3VuZA==\x07");

    buffer.screen_mut().set_osc52_write_allowed(true);

    assert_eq!(buffer.screen_mut().take_clipboard(), None);
    feed(&mut buffer, "\x1b]52;c;YWN0aXZl\x07");
    assert_eq!(
        buffer.screen_mut().take_clipboard(),
        Some("active".to_string())
    );
}

#[test]
fn osc_52_rejects_payloads_larger_than_the_clipboard_limit() {
    let mut buffer = TerminalBuffer::new(10, 2);
    buffer.screen_mut().set_osc52_write_allowed(true);
    let encoded_len = (MAX_OSC52_DECODED_BYTES / 3 + 1) * 4;
    let sequence = format!("\x1b]52;c;{}\x07", "A".repeat(encoded_len));

    feed(&mut buffer, &sequence);

    assert_eq!(buffer.screen_mut().take_clipboard(), None);
}

#[test]
fn styled_lines_range_matches_full_listing_and_clamps() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "one\r\ntwo\r\nthree\r\nfour");

    let screen = buffer.screen();
    assert_eq!(screen.line_count(), 4);

    let all = screen.styled_lines();
    assert_eq!(screen.styled_lines_range(0..4), all);
    assert_eq!(screen.styled_lines_range(1..3), all[1..3].to_vec());
    // Out-of-range requests clamp instead of panicking.
    assert_eq!(screen.styled_lines_range(3..99), all[3..].to_vec());
    assert!(screen.styled_lines_range(50..60).is_empty());
}

#[test]
fn autowrap_off_overwrites_the_last_column() {
    let mut buffer = TerminalBuffer::new(5, 2);

    feed(&mut buffer, "\x1b[?7labcdefg");
    assert_eq!(buffer.screen().screen_lines(), vec!["abcdg", ""]);

    // Re-enabling autowrap restores wrapping from the pending position.
    feed(&mut buffer, "\x1b[?7hhi");
    assert_eq!(buffer.screen().screen_lines(), vec!["abcdg", "hi"]);
}

#[test]
fn private_mode_list_sets_every_mode_in_the_sequence() {
    use openxterm::term_screen::MouseMode;

    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "\x1b[?1002;1006h");
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Drag);
    assert!(buffer.screen().sgr_mouse());

    feed(&mut buffer, "\x1b[?1002;1006l");
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Off);
    assert!(!buffer.screen().sgr_mouse());
}

#[test]
fn private_marker_sequences_do_not_hit_plain_csi_arms() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "one\r\ntwo\r\nthree");

    // XTSAVE/XTRESTORE (mc's mouse save/restore) must not save-cursor,
    // set margins, home the cursor, or scroll.
    feed(
        &mut buffer,
        "\x1b7\x1b[3;2H\x1b[?1000s\x1b[?1000r\x1b[?1;1;0S",
    );
    assert_eq!(buffer.screen().cursor(), (2, 1));
    assert_eq!(
        buffer.screen().screen_lines(),
        vec!["one", "two", "three", ""]
    );
    // The DECSC slot still holds the position saved by ESC 7.
    feed(&mut buffer, "\x1b8");
    assert_eq!(buffer.screen().cursor(), (2, 5));
}

#[test]
fn application_cursor_keys_mode_tracks_decckm() {
    let mut buffer = TerminalBuffer::new(10, 2);
    assert!(!buffer.screen().application_cursor_keys());
    feed(&mut buffer, "\x1b[?1h");
    assert!(buffer.screen().application_cursor_keys());
    feed(&mut buffer, "\x1b[?1l");
    assert!(!buffer.screen().application_cursor_keys());
}

#[test]
fn text_in_range_extracts_partial_and_full_lines() {
    let mut buffer = TerminalBuffer::new(10, 3);
    feed(&mut buffer, "alpha\r\nbravo\r\ncharlie");

    let screen = buffer.screen();
    // Within one line, inclusive columns.
    assert_eq!(screen.text_in_range((0, 1), (0, 3)), "lph");
    // Across lines: tail of the first, all of the middle, head of the last.
    assert_eq!(screen.text_in_range((0, 3), (2, 2)), "ha\nbravo\ncha");
    // Reversed endpoints normalize.
    assert_eq!(screen.text_in_range((2, 2), (0, 3)), "ha\nbravo\ncha");
    // Columns past the line end clamp instead of panicking.
    assert_eq!(screen.text_in_range((1, 0), (1, 99)), "bravo");
}

#[test]
fn scrollback_eviction_counter_tracks_dropped_lines() {
    let mut buffer = TerminalBuffer::new(10, 2);
    assert_eq!(buffer.screen().scrollback_evicted(), 0);

    // Fill scrollback to its cap (2000), then push two more lines.
    for i in 0..2003 {
        feed(&mut buffer, &format!("line{i}\r\n"));
    }
    // 2004 lines total went through a 2-row screen: 2002 reached
    // scrollback, evicting 2 past the 2000 cap.
    assert_eq!(buffer.screen().scrollback_evicted(), 2);
    assert_eq!(buffer.screen().line_count(), 2002);
}

#[test]
fn clearing_scrollback_keeps_the_live_screen_and_advances_eviction() {
    let mut buffer = TerminalBuffer::new(10, 2);
    for i in 0..6 {
        feed(&mut buffer, &format!("line{i}\r\n"));
    }
    // 7 lines through a 2-row screen: 5 in scrollback, 2 live.
    assert_eq!(buffer.screen().line_count(), 7);

    let dropped = buffer.screen_mut().clear_scrollback();
    assert_eq!(dropped, 5);
    assert_eq!(buffer.screen().line_count(), 2);
    // The eviction counter advances so stored selection endpoints remap
    // exactly as they do when the cap evicts lines.
    assert_eq!(buffer.screen().scrollback_evicted(), 5);
    // The live rows are untouched.
    assert_eq!(buffer.screen().screen_lines()[0], "line5");

    // Clearing again is a no-op.
    assert_eq!(buffer.screen_mut().clear_scrollback(), 0);
    assert_eq!(buffer.screen().scrollback_evicted(), 5);
}

#[test]
fn wide_characters_occupy_two_columns_with_hidden_continuation() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "a\u{4f60}\u{597d}b");

    // 'a' + two CJK chars (2 cols each) + 'b' = cursor at column 6.
    assert_eq!(buffer.screen().cursor(), (0, 6));
    // Plain-text extraction skips the continuation cells.
    assert_eq!(buffer.screen().screen_lines()[0], "a\u{4f60}\u{597d}b");

    // Overwriting one half of a wide char blanks the orphaned partner.
    feed(&mut buffer, "\x1b[1;2Hx");
    assert_eq!(buffer.screen().screen_lines()[0], "ax \u{597d}b");
}

#[test]
fn wide_character_wraps_when_only_one_column_remains() {
    let mut buffer = TerminalBuffer::new(4, 2);
    feed(&mut buffer, "abc\u{4f60}");

    assert_eq!(buffer.screen().screen_lines(), vec!["abc", "\u{4f60}"]);
}

#[test]
fn insert_mode_shifts_existing_text_right() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "abcdef");

    feed(&mut buffer, "\x1b[1;3H\x1b[4hXY\x1b[4l");
    assert_eq!(buffer.screen().screen_lines()[0], "abXYcdef");

    // Replace mode again: overwrites in place.
    feed(&mut buffer, "Z");
    assert_eq!(buffer.screen().screen_lines()[0], "abXYZdef");
}

#[test]
fn rep_repeats_the_last_printed_character() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "ab\x1b[3b");
    assert_eq!(buffer.screen().screen_lines()[0], "abbbb");
}

#[test]
fn custom_tab_stops_via_hts_tbc_and_cbt() {
    let mut buffer = TerminalBuffer::new(20, 2);

    // Clear all stops, set stops at columns 3 and 10.
    feed(&mut buffer, "\x1b[3g\x1b[1;4H\x1bH\x1b[1;11H\x1bH\x1b[1;1H");
    feed(&mut buffer, "a\tb\tc");
    assert_eq!(buffer.screen().screen_lines()[0], "a  b      c");

    // CBT moves back to the previous stop.
    feed(&mut buffer, "\x1b[Z\x1b[ZX");
    assert_eq!(buffer.screen().cursor(), (0, 4));
}

#[test]
fn cursor_style_tracks_decscusr() {
    use openxterm::term_screen::CursorStyle;

    let mut buffer = TerminalBuffer::new(10, 2);
    assert_eq!(buffer.screen().cursor_style(), CursorStyle::Block);
    feed(&mut buffer, "\x1b[4 q");
    assert_eq!(buffer.screen().cursor_style(), CursorStyle::Underline);
    feed(&mut buffer, "\x1b[6 q");
    assert_eq!(buffer.screen().cursor_style(), CursorStyle::Bar);
    feed(&mut buffer, "\x1b[0 q");
    assert_eq!(buffer.screen().cursor_style(), CursorStyle::Block);
}

#[test]
fn origin_mode_addresses_rows_relative_to_the_margins() {
    let mut buffer = TerminalBuffer::new(10, 6);

    // Margins rows 3-5 (1-based), origin mode on: CUP 1;1 is the margin top.
    feed(&mut buffer, "\x1b[3;5r\x1b[?6h\x1b[1;1HA");
    assert_eq!(buffer.screen().screen_lines()[2], "A");

    // Rows clamp to the bottom margin instead of the screen bottom.
    feed(&mut buffer, "\x1b[9;1HB");
    assert_eq!(buffer.screen().screen_lines()[4], "B");

    // Leaving origin mode homes to the true top-left.
    feed(&mut buffer, "\x1b[?6lC");
    assert_eq!(buffer.screen().screen_lines()[0], "C");
}

#[test]
fn blink_attribute_round_trips_through_sgr() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "\x1b[5ma\x1b[25mb");

    let cells = &buffer.screen().styled_lines()[0];
    assert!(cells[0].style.blink);
    assert!(!cells[1].style.blink);
}

#[test]
fn soft_and_full_resets_restore_defaults() {
    use openxterm::term_screen::{CursorStyle, MouseMode};

    let mut buffer = TerminalBuffer::new(10, 4);
    feed(
        &mut buffer,
        "text\x1b[2;3r\x1b[?6h\x1b[4h\x1b[?25l\x1b[5 q\x1b[?1000h\x1b[31m",
    );

    // DECSTR: modes reset, content kept.
    feed(&mut buffer, "\x1b[!p");
    assert!(buffer.screen().cursor_visible());
    assert_eq!(buffer.screen().cursor_style(), CursorStyle::Block);
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Off);
    assert_eq!(buffer.screen().screen_lines()[0], "text");
    // Pen is default again: new text carries no color.
    feed(&mut buffer, "\x1b[1;1HX");
    assert_eq!(buffer.screen().styled_lines()[0][0].style.fg, None);

    // RIS: also clears the screen and homes the cursor.
    feed(&mut buffer, "more\x1b");
    feed(&mut buffer, "c");
    assert!(buffer.screen().screen_lines().iter().all(String::is_empty));
    assert_eq!(buffer.screen().cursor(), (0, 0));
}

#[test]
fn bel_control_byte_increments_the_bell_count() {
    let mut buffer = TerminalBuffer::new(10, 2);
    assert_eq!(buffer.screen().bell_count(), 0);

    // A BEL rings once; surrounding printable text does not.
    feed(&mut buffer, "hi\x07there");
    assert_eq!(buffer.screen().bell_count(), 1);
    assert_eq!(buffer.screen().screen_lines()[0], "hithere");

    feed(&mut buffer, "\x07\x07");
    assert_eq!(buffer.screen().bell_count(), 3);
}

#[test]
fn lowering_the_scrollback_cap_evicts_the_oldest_lines() {
    let mut buffer = TerminalBuffer::new(10, 1);
    // 250 lines scroll through a one-row screen: "l249" is live (no trailing
    // newline), "l0".."l248" sit in scrollback (all under the 2000-line
    // default, so none are lost yet).
    for index in 0..249 {
        feed(&mut buffer, &format!("l{index}\r\n"));
    }
    feed(&mut buffer, "l249");
    assert_eq!(buffer.screen().all_lines().len(), 250);
    assert_eq!(buffer.screen().scrollback_evicted(), 0);

    // Shrinking the cap to 100 keeps the 100 newest scrollback rows plus the
    // live row, dropping the 149 oldest and advancing the eviction counter.
    buffer.screen_mut().set_max_scrollback(100);
    assert_eq!(buffer.screen().max_scrollback(), 100);
    let lines = buffer.screen().all_lines();
    assert_eq!(lines.len(), 101);
    assert_eq!(lines.first().map(String::as_str), Some("l149"));
    assert_eq!(lines.last().map(String::as_str), Some("l249"));
    assert_eq!(buffer.screen().scrollback_evicted(), 149);
}

#[test]
fn the_scrollback_cap_is_clamped_to_the_supported_range() {
    use openxterm::term_screen::{MAX_SCROLLBACK, MIN_SCROLLBACK};

    let mut buffer = TerminalBuffer::new(10, 1);
    buffer.screen_mut().set_max_scrollback(0);
    assert_eq!(buffer.screen().max_scrollback(), MIN_SCROLLBACK);
    buffer.screen_mut().set_max_scrollback(usize::MAX);
    assert_eq!(buffer.screen().max_scrollback(), MAX_SCROLLBACK);
}

#[test]
fn history_recording_captures_finalized_lines_only() {
    let mut buffer = TerminalBuffer::new(10, 1);
    buffer.screen_mut().set_record_history(true);
    // Nothing has scrolled off yet.
    assert!(buffer.screen_mut().take_pending_history().is_empty());

    // On a one-row screen, each newline finalizes the previous line; the
    // last (still-live) line is not captured until it scrolls too.
    feed(&mut buffer, "one\r\ntwo\r\nthree");
    assert_eq!(
        buffer.screen_mut().take_pending_history(),
        vec!["one".to_string(), "two".to_string()]
    );
    // Draining is one-shot.
    assert!(buffer.screen_mut().take_pending_history().is_empty());

    // Disabling recording discards anything captured but not yet drained.
    feed(&mut buffer, "\r\nfour");
    buffer.screen_mut().set_record_history(false);
    assert!(buffer.screen_mut().take_pending_history().is_empty());

    // With recording off, finalized lines are no longer captured.
    feed(&mut buffer, "\r\nfive");
    assert!(buffer.screen_mut().take_pending_history().is_empty());
}

#[test]
fn raising_the_scrollback_cap_keeps_existing_history() {
    let mut buffer = TerminalBuffer::new(10, 1);
    for index in 0..5 {
        feed(&mut buffer, &format!("l{index}\r\n"));
    }
    let before = buffer.screen().all_lines();

    buffer.screen_mut().set_max_scrollback(10_000);
    assert_eq!(buffer.screen().all_lines(), before);
    assert_eq!(buffer.screen().scrollback_evicted(), 0);
}

// --- Combining marks and grapheme-to-cell behavior -----------------------

#[test]
fn combining_mark_merges_onto_the_base_without_advancing_the_cursor() {
    let mut buffer = TerminalBuffer::new(10, 1);
    feed(&mut buffer, "e\u{0301}"); // e + COMBINING ACUTE ACCENT

    // The mark occupies no column, so the grid does not shift.
    assert_eq!(buffer.screen().cursor(), (0, 1));
    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].character, 'e');
    assert!(cells[0].has_combining());
    assert_eq!(
        cells[0].combining_marks().collect::<Vec<_>>(),
        vec!['\u{0301}']
    );
    // Extraction yields the composed grapheme, not a bare base.
    assert_eq!(cells[0].glyph().collect::<String>(), "e\u{0301}");
    assert_eq!(buffer.screen().screen_lines()[0], "e\u{0301}");
    assert_eq!(buffer.screen().text_in_range((0, 0), (0, 0)), "e\u{0301}");
}

#[test]
fn combining_marks_stack_up_to_the_cap_then_extra_marks_drop() {
    let mut buffer = TerminalBuffer::new(10, 1);
    let marks = ['\u{0301}', '\u{0302}', '\u{0303}', '\u{0308}', '\u{0327}'];
    let mut input = String::from("a");
    input.extend(marks);
    feed(&mut buffer, &input);

    assert_eq!(buffer.screen().cursor(), (0, 1));
    let kept: Vec<char> = buffer.screen().styled_lines()[0][0]
        .combining_marks()
        .collect();
    assert_eq!(kept.len(), MAX_COMBINING_MARKS);
    assert_eq!(kept, marks[..MAX_COMBINING_MARKS].to_vec());
}

#[test]
fn combining_mark_attaches_to_a_wide_characters_lead_cell() {
    let mut buffer = TerminalBuffer::new(10, 1);
    feed(&mut buffer, "中\u{0301}"); // wide CJK base + combining mark

    assert_eq!(buffer.screen().cursor(), (0, 2));
    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells.len(), 2);
    assert_eq!(cells[0].character, '中');
    assert_eq!(
        cells[0].combining_marks().collect::<Vec<_>>(),
        vec!['\u{0301}']
    );
    assert!(cells[1].is_wide_continuation());
    assert!(!cells[1].has_combining());
    assert_eq!(buffer.screen().screen_lines()[0], "中\u{0301}");
}

#[test]
fn leading_combining_mark_without_a_base_is_dropped() {
    let mut buffer = TerminalBuffer::new(10, 1);
    feed(&mut buffer, "\u{0301}abc");

    assert_eq!(buffer.screen().cursor(), (0, 3));
    assert_eq!(buffer.screen().screen_lines()[0], "abc");
    assert!(!buffer.screen().styled_lines()[0][0].has_combining());
}

#[test]
fn combining_mark_at_the_right_margin_attaches_to_the_last_column() {
    let mut buffer = TerminalBuffer::new(3, 2);
    // Fill the row exactly (entering deferred-wrap) then combine.
    feed(&mut buffer, "abc\u{0301}");

    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells.len(), 3);
    assert_eq!(cells[2].character, 'c');
    assert_eq!(
        cells[2].combining_marks().collect::<Vec<_>>(),
        vec!['\u{0301}']
    );
    // The mark did not spill onto a new row.
    assert_eq!(
        buffer.screen().screen_lines().get(1).map(String::as_str),
        Some("")
    );
}

#[test]
fn overwriting_a_combined_cell_replaces_its_marks() {
    let mut buffer = TerminalBuffer::new(10, 1);
    feed(&mut buffer, "e\u{0301}"); // é
    feed(&mut buffer, "\rx"); // return to column 0 and overwrite

    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells[0].character, 'x');
    assert!(
        !cells[0].has_combining(),
        "stale combining marks must not survive an overwrite"
    );
    assert_eq!(buffer.screen().screen_lines()[0], "x");
}

#[test]
fn combining_marks_survive_resize_and_range_extraction() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "cafe\u{0301}"); // "café" with a decomposed accent
    buffer.screen_mut().resize(6, 2);

    assert_eq!(buffer.screen().screen_lines()[0], "cafe\u{0301}");
    assert_eq!(
        buffer.screen().text_in_range((0, 0), (0, 3)),
        "cafe\u{0301}"
    );
}

#[test]
fn text_in_range_keeps_a_wide_chars_combining_mark_and_drops_the_continuation() {
    let mut buffer = TerminalBuffer::new(10, 1);
    // Narrow, wide base + mark, narrow. Cells: [0]='a', [1]='中' (+mark,
    // lead), [2]=continuation, [3]='b'.
    feed(&mut buffer, "a中\u{0301}b");

    // The whole span keeps the mark and never emits the continuation NUL.
    let whole = buffer.screen().text_in_range((0, 0), (0, 3));
    assert_eq!(whole, "a中\u{0301}b");
    assert!(!whole.contains('\u{0}'));

    // A selection on the wide char's lead column includes its mark.
    assert_eq!(buffer.screen().text_in_range((0, 1), (0, 1)), "中\u{0301}");

    // Spanning lead through continuation yields the grapheme exactly once.
    let spanning = buffer.screen().text_in_range((0, 1), (0, 2));
    assert_eq!(spanning, "中\u{0301}");
    assert!(!spanning.contains('\u{0}'));
}

#[test]
fn box_drawing_block_braille_and_powerline_glyphs_occupy_one_cell() {
    // Box drawing, block elements, Braille, and a Powerline separator are
    // all single-width: each advances the cursor one column and lives in
    // exactly one cell.
    for glyph in ['─', '│', '┌', '█', '▚', '⣿', '\u{E0B0}'] {
        let mut buffer = TerminalBuffer::new(10, 1);
        feed(&mut buffer, &glyph.to_string());
        assert_eq!(
            buffer.screen().cursor(),
            (0, 1),
            "{glyph:?} (U+{:04X}) should be one column wide",
            glyph as u32
        );
        let cells = &buffer.screen().styled_lines()[0];
        assert_eq!(cells.len(), 1);
        assert_eq!(cells[0].character, glyph);
        assert!(!cells[0].is_wide_continuation());
    }
}

#[test]
fn cjk_and_emoji_occupy_two_cells_with_a_continuation() {
    for glyph in ['中', '文', '😀', '🚀'] {
        let mut buffer = TerminalBuffer::new(10, 1);
        feed(&mut buffer, &glyph.to_string());
        assert_eq!(
            buffer.screen().cursor(),
            (0, 2),
            "{glyph:?} (U+{:04X}) should be two columns wide",
            glyph as u32
        );
        let cells = &buffer.screen().styled_lines()[0];
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0].character, glyph);
        assert!(cells[1].is_wide_continuation());
        assert_eq!(buffer.screen().screen_lines()[0], glyph.to_string());
    }
}

#[test]
fn emoji_variation_selector_combines_onto_a_narrow_base() {
    let mut buffer = TerminalBuffer::new(10, 1);
    feed(&mut buffer, "\u{2764}\u{FE0F}"); // ❤ + VARIATION SELECTOR-16

    // U+2764 is narrow; VS16 is zero-width and merges rather than shifting.
    assert_eq!(buffer.screen().cursor(), (0, 1));
    let cells = &buffer.screen().styled_lines()[0];
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].character, '\u{2764}');
    assert_eq!(
        cells[0].combining_marks().collect::<Vec<_>>(),
        vec!['\u{FE0F}']
    );
    assert_eq!(buffer.screen().screen_lines()[0], "\u{2764}\u{FE0F}");
}

#[test]
fn osc7_reports_a_host_and_a_decoded_path() {
    let reported = parse_osc7_cwd(b"file://build-01/srv/www/Release%20Notes").expect("parses");
    assert_eq!(
        reported,
        ReportedCwd {
            host: "build-01".to_string(),
            path: "/srv/www/Release Notes".to_string(),
        }
    );

    // `file:///path` has an empty authority, which means "this machine". The
    // distinction is load-bearing: it is how a local shell's directory is told
    // apart from one on the far end of an ssh connection.
    let local = parse_osc7_cwd(b"file:///home/ada").expect("parses");
    assert_eq!(local.host, "");
    assert_eq!(local.path, "/home/ada");

    // RFC 3986 says the scheme is case-insensitive.
    assert_eq!(
        parse_osc7_cwd(b"FILE://host/tmp").expect("parses").path,
        "/tmp"
    );

    // Non-ASCII path components survive the round trip as UTF-8.
    assert_eq!(
        parse_osc7_cwd(b"file://host/srv/caf%C3%A9")
            .expect("parses")
            .path,
        "/srv/café"
    );
}

#[test]
fn osc7_refuses_everything_it_does_not_fully_understand() {
    // The far end writes this string, so anything unexpected is dropped rather
    // than guessed at.
    for rejected in [
        // Not a path at all.
        &b""[..],
        b"file://host",
        b"host/tmp",
        // A scheme we do not understand is not a directory.
        b"http://host/tmp",
        b"ssh://host/tmp",
        b"/plain/path",
        // Malformed percent escapes: truncated, short, and non-hex.
        b"file://host/tmp/%",
        b"file://host/tmp/%2",
        b"file://host/tmp/%zz",
        // Control characters must never reach a path: a newline in an sftp
        // batch line is a second command.
        b"file://host/tmp/%0Arm%20-rf",
        b"file://host/tmp/%00",
        // Invalid UTF-8 after decoding.
        b"file://host/tmp/%FF%FE",
    ] {
        assert!(
            parse_osc7_cwd(rejected).is_none(),
            "{:?} should be refused",
            String::from_utf8_lossy(rejected)
        );
    }

    // `..` is deliberately *not* refused, and not resolved here either: it is a
    // legal absolute path, and the callers already normalize it - `RemotePath`
    // for a remote browser, `Path` for a local one. Doing it in both places
    // would only risk the two disagreeing about the answer.
    assert_eq!(
        parse_osc7_cwd(b"file://host/srv/../etc")
            .expect("parses")
            .path,
        "/srv/../etc"
    );
    assert_eq!(
        openxterm::sftp::RemotePath::new("/srv/../etc")
            .expect("normalizes")
            .as_str(),
        "/etc"
    );

    // Bounded, because `vte` buffers an OSC payload unboundedly under `std` -
    // the far end decides how much it sends.
    let mut huge = b"file://host".to_vec();
    huge.extend(std::iter::repeat_n(b'/', MAX_OSC7_BYTES));
    assert!(huge.len() > MAX_OSC7_BYTES);
    assert!(
        parse_osc7_cwd(&huge).is_none(),
        "an oversized payload is refused"
    );
}

#[test]
fn osc7_reaches_the_screen_and_is_taken_once() {
    let mut buffer = TerminalBuffer::new(20, 4);
    // No report yet.
    assert_eq!(buffer.screen_mut().take_reported_cwd(), None);

    feed(&mut buffer, "\x1b]7;file://build-01/srv/www\x1b\\");
    let taken = buffer
        .screen_mut()
        .take_reported_cwd()
        .expect("the screen captured the report");
    assert_eq!(taken.host, "build-01");
    assert_eq!(taken.path, "/srv/www");
    // Taken once: a shell re-emitting the same directory every prompt must not
    // keep yanking a browser the user has since moved.
    assert_eq!(buffer.screen_mut().take_reported_cwd(), None);

    // A malformed report leaves no state behind at all.
    feed(&mut buffer, "\x1b]7;http://host/tmp\x1b\\");
    assert_eq!(buffer.screen_mut().take_reported_cwd(), None);

    // The last report of several wins, which is what following a prompt means.
    feed(
        &mut buffer,
        "\x1b]7;file://h/one\x1b\\\x1b]7;file://h/two\x1b\\",
    );
    assert_eq!(
        buffer.screen_mut().take_reported_cwd().map(|c| c.path),
        Some("/two".to_string())
    );

    // OSC 7 must not disturb the window title, which shares the dispatch.
    feed(&mut buffer, "\x1b]0;my title\x07");
    feed(&mut buffer, "\x1b]7;file://h/three\x1b\\");
    assert_eq!(buffer.screen().title(), Some("my title"));
}

/// ?1002 and ?1003 were parsed and stored but no motion event was ever sent,
/// so both behaved exactly like ?1000. This is the decision that was missing.
#[test]
fn motion_reporting_follows_the_mode_the_application_selected() {
    use openxterm::term_screen::{mouse_motion_button, MouseMode, NO_BUTTON};

    // ?1002: only while a button is held.
    assert_eq!(mouse_motion_button(MouseMode::Drag, Some(0)), Some(0));
    assert_eq!(mouse_motion_button(MouseMode::Drag, Some(2)), Some(2));
    assert_eq!(mouse_motion_button(MouseMode::Drag, None), None);

    // ?1003: always, falling back to the no-button code.
    assert_eq!(mouse_motion_button(MouseMode::Any, Some(1)), Some(1));
    assert_eq!(mouse_motion_button(MouseMode::Any, None), Some(NO_BUTTON));

    // ?1000 reports presses and releases only, and Off reports nothing.
    assert_eq!(mouse_motion_button(MouseMode::Clicks, Some(0)), None);
    assert_eq!(mouse_motion_button(MouseMode::Clicks, None), None);
    assert_eq!(mouse_motion_button(MouseMode::Off, Some(0)), None);
}

/// A motion report is the button code with bit 5 set, in both encodings.
#[test]
fn motion_events_set_the_motion_flag_in_both_encodings() {
    use openxterm::term_screen::{encode_mouse_event, MOTION_FLAG, NO_BUTTON};

    // Left button dragged to column 10, row 5 (0-based) in SGR: button 32,
    // coordinates 1-based.
    assert_eq!(
        encode_mouse_event(MOTION_FLAG, 9, 4, true, true),
        b"\x1b[<32;10;5M".to_vec()
    );
    // Right button dragged: 2 + 32.
    assert_eq!(
        encode_mouse_event(2 + MOTION_FLAG, 0, 0, true, true),
        b"\x1b[<34;1;1M".to_vec()
    );
    // ?1003 with nothing held: 3 + 32.
    assert_eq!(
        encode_mouse_event(NO_BUTTON + MOTION_FLAG, 0, 0, true, true),
        b"\x1b[<35;1;1M".to_vec()
    );

    // X10 puts the same flag in the button byte: 32 + (0 + 32) = 64.
    assert_eq!(
        encode_mouse_event(MOTION_FLAG, 0, 0, true, false),
        vec![0x1b, b'[', b'M', 64, 33, 33]
    );
    // And a plain press is unchanged: 32 + 0.
    assert_eq!(
        encode_mouse_event(0, 0, 0, true, false),
        vec![0x1b, b'[', b'M', 32, 33, 33]
    );
}

// ---- Reflow on width change ----------------------------------------------
//
// A soft-wrapped line is one line of output that happened to be wider than the
// screen. Changing the width re-wraps it, the way GNOME Terminal, Konsole and
// Alacritty do. Truncating it instead threw away everything right of the new
// edge, and growing the window back could not bring it back.

#[test]
fn narrowing_rewraps_a_line_instead_of_cutting_it_off() {
    let mut buffer = TerminalBuffer::new(40, 6);
    feed(&mut buffer, "0123456789abcdefghijklmnopqrst");

    buffer.screen_mut().resize(10, 6);

    assert_eq!(
        &buffer.screen().screen_lines()[..3],
        &["0123456789", "abcdefghij", "klmnopqrst"]
    );
}

#[test]
fn widening_joins_soft_wrapped_rows_back_into_one_line() {
    let mut buffer = TerminalBuffer::new(10, 6);
    feed(&mut buffer, "0123456789abcdefghijklmnopqrst");
    assert_eq!(buffer.screen().screen_lines()[1], "abcdefghij");

    buffer.screen_mut().resize(40, 6);

    assert_eq!(
        buffer.screen().screen_lines()[0],
        "0123456789abcdefghijklmnopqrst"
    );
    assert_eq!(buffer.screen().screen_lines()[1], "");
}

#[test]
fn widening_never_joins_lines_the_program_ended_itself() {
    let mut buffer = TerminalBuffer::new(10, 4);
    // Exactly ten characters, then an explicit newline: the row is full but
    // was ended by CR LF, not by wrapping.
    feed(&mut buffer, "0123456789\r\nnext");

    buffer.screen_mut().resize(30, 4);

    assert_eq!(
        &buffer.screen().screen_lines()[..2],
        &["0123456789", "next"]
    );
}

/// The bug as a user met it: drag the window narrower and back, and the
/// middle of every long line was gone.
#[test]
fn a_shrink_and_regrow_round_trips_wrapped_output_losslessly() {
    let line: String = (1..=60)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("-");
    let mut buffer = TerminalBuffer::new(150, 10);
    feed(&mut buffer, &format!("{line}\r\n$ "));
    let before = buffer.screen().all_lines();

    buffer.screen_mut().resize(63, 10);
    buffer.screen_mut().resize(150, 10);

    assert_eq!(buffer.screen().all_lines(), before);
}

#[test]
fn the_cursor_stays_on_the_same_character_across_a_reflow() {
    let mut buffer = TerminalBuffer::new(20, 5);
    feed(&mut buffer, "0123456789abcdef");
    assert_eq!(buffer.screen().cursor(), (0, 16));

    buffer.screen_mut().resize(10, 5);
    assert_eq!(
        buffer.screen().cursor(),
        (1, 6),
        "after 'f' on the second row"
    );

    feed(&mut buffer, "X");
    assert_eq!(buffer.screen().screen_lines()[1], "abcdefX");
}

/// A prompt ends in a space and the shell parks the cursor after it. That
/// trailing space is content the cursor depends on, not padding to trim.
#[test]
fn a_prompts_trailing_space_survives_a_reflow() {
    let mut buffer = TerminalBuffer::new(20, 4);
    feed(&mut buffer, "user$ ");

    buffer.screen_mut().resize(12, 4);
    feed(&mut buffer, "ls");

    assert_eq!(buffer.screen().screen_lines()[0], "user$ ls");
}

#[test]
fn reflow_never_splits_a_wide_character_across_rows() {
    let mut buffer = TerminalBuffer::new(20, 4);
    // a, then four double-width characters: 9 columns in all.
    feed(&mut buffer, "a中文字符");

    buffer.screen_mut().resize(4, 4);

    let lines = buffer.screen().screen_lines();
    // "a中" fills three columns; "文" would straddle the edge, so it starts
    // the next row instead of being cut in half.
    assert_eq!(&lines[..3], &["a中", "文字", "符"]);
}

#[test]
fn lines_already_in_scrollback_reflow_too() {
    let mut buffer = TerminalBuffer::new(10, 2);
    feed(&mut buffer, "0123456789abcde\r\nx\r\ny");
    // "0123456789" + "abcde" are now in scrollback, "x" and "y" on screen.
    assert_eq!(buffer.screen().all_lines()[..2], ["0123456789", "abcde"]);

    buffer.screen_mut().resize(20, 2);

    assert_eq!(
        buffer.screen().all_lines(),
        vec!["0123456789abcde", "x", "y"]
    );
}

/// Every stored line number means something else after a reflow, so
/// selections and search hits keyed on them must be dropped rather than
/// pointed at different text. Advancing the eviction counter past every line
/// is how the pane learns that.
#[test]
fn a_reflow_invalidates_stored_line_positions() {
    let mut buffer = TerminalBuffer::new(10, 3);
    feed(&mut buffer, "0123456789abc");
    let evicted = buffer.screen().scrollback_evicted();
    let lines = buffer.screen().line_count() as u64;

    buffer.screen_mut().resize(5, 3);

    assert!(buffer.screen().scrollback_evicted() >= evicted + lines);
}

#[test]
fn a_height_only_resize_does_not_invalidate_line_positions() {
    let mut buffer = TerminalBuffer::new(10, 6);
    feed(&mut buffer, "$ ");
    let evicted = buffer.screen().scrollback_evicted();

    buffer.screen_mut().resize(10, 3);

    assert_eq!(buffer.screen().scrollback_evicted(), evicted);
}

#[test]
fn the_primary_screen_reflows_while_an_application_holds_the_alternate_one() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "0123456789abcde\x1b[?1049h");

    buffer.screen_mut().resize(20, 4);
    feed(&mut buffer, "\x1b[?1049l");

    assert_eq!(buffer.screen().screen_lines()[0], "0123456789abcde");
}

/// Copying a command that wrapped on screen has to give back one line, or
/// pasting it into a shell runs the first half on its own.
#[test]
fn copying_across_a_soft_wrap_does_not_insert_a_line_break() {
    let mut buffer = TerminalBuffer::new(10, 4);
    feed(&mut buffer, "echo 12345 67890\r\nnext");

    assert_eq!(
        buffer.screen().text_in_range((0, 0), (2, 3)),
        "echo 12345 67890\nnext"
    );
}

#[test]
fn copying_keeps_a_space_that_falls_exactly_at_a_wrap() {
    let mut buffer = TerminalBuffer::new(5, 3);
    feed(&mut buffer, "abcd efgh");

    assert_eq!(buffer.screen().text_in_range((0, 0), (1, 3)), "abcd efgh");
}

/// Once scrollback is full, the row that falls off its far end is reused for
/// the line scrolling in. It must come back blank and full width, not
/// carrying the old line's text, and the eviction count still advances.
#[test]
fn rows_reused_past_the_scrollback_cap_come_back_blank() {
    let mut buffer = TerminalBuffer::new(12, 3);
    buffer.screen_mut().set_max_scrollback(100);
    for line in 0..400 {
        feed(&mut buffer, &format!("line {line:04}xx\r\n"));
    }
    feed(&mut buffer, "\x1b[42m\r\n\x1b[0m");

    let screen = buffer.screen();
    assert_eq!(screen.scrollback_evicted(), 400 + 1 - 2 - 100);
    let all = screen.all_lines();
    assert_eq!(all.len(), 100 + 3);
    assert_eq!(all[0], format!("line {:04}xx", 400 + 1 - 2 - 100));
    assert_eq!(screen.screen_lines(), vec!["line 0399xx", "", ""]);
    // A line scrolled in under a coloured pen takes that background across
    // its whole width, as a freshly made row would.
    let bottom = screen.styled_lines_range(102..103).remove(0);
    assert_eq!(bottom.len(), 12);
    assert!(bottom
        .iter()
        .all(|cell| cell.character == ' ' && cell.style.bg.is_some()));
}

/// The alternate screen keeps nothing in scrollback; its scrolled rows are
/// reused directly and must also arrive blank.
#[test]
fn alternate_screen_scrolling_reuses_rows_blank() {
    let mut buffer = TerminalBuffer::new(8, 3);
    feed(&mut buffer, "\x1b[?1049h");
    for line in 0..10 {
        feed(&mut buffer, &format!("alt {line}\r\n"));
    }

    assert_eq!(buffer.screen().screen_lines(), vec!["alt 8", "alt 9", ""]);
}

// --- Grapheme clusters: widths follow `wcwidth` (unicode-width), which is
// what shells and editors use to place the cursor, so the grid never drifts
// from the application's idea of it. Zero-width parts attach to the cell
// before them; text extraction and search give back exactly what was sent.

/// Every cell of row 0 as (base character, marks), continuation cells as
/// '\0'.
fn cells_of(buffer: &TerminalBuffer, row: usize) -> Vec<(char, String)> {
    buffer.screen().styled_lines()[row]
        .iter()
        .map(|cell| (cell.character, cell.combining_marks().collect()))
        .collect()
}

#[test]
fn a_skin_tone_emoji_keeps_its_wcwidth_columns_and_extracts_whole() {
    let mut buffer = TerminalBuffer::new(10, 1);
    feed(&mut buffer, "👍🏽x");
    // 👍 (2) + 🏽 (2, a modifier wcwidth counts as wide) + x.
    assert_eq!(buffer.screen().cursor(), (0, 5));
    let cells = cells_of(&buffer, 0);
    assert_eq!(cells[0].0, '👍');
    assert_eq!(cells[2].0, '🏽');
    assert_eq!(cells[4].0, 'x');
    assert_eq!(buffer.screen().screen_lines()[0], "👍🏽x");
    assert_eq!(buffer.screen().text_in_range((0, 0), (0, 4)), "👍🏽x");
}

#[test]
fn a_zwj_family_extracts_exactly_with_its_joiners() {
    let family = "👨\u{200d}👩\u{200d}👧";
    let mut buffer = TerminalBuffer::new(12, 1);
    feed(&mut buffer, family);
    feed(&mut buffer, "!");
    // Three wide emoji; each joiner rides on the emoji before it.
    assert_eq!(buffer.screen().cursor(), (0, 7));
    let cells = cells_of(&buffer, 0);
    assert_eq!(cells[0], ('👨', "\u{200d}".to_string()));
    assert_eq!(cells[2], ('👩', "\u{200d}".to_string()));
    assert_eq!(cells[4], ('👧', String::new()));
    assert_eq!(buffer.screen().screen_lines()[0], format!("{family}!"));
}

#[test]
fn hangul_jamo_compose_into_one_wide_cell() {
    // ᄀ (initial, wide) + ᅡ (medial vowel, zero width) is the syllable 가
    // written in conjoining jamo.
    let mut buffer = TerminalBuffer::new(6, 1);
    feed(&mut buffer, "\u{1100}\u{1161}a");
    assert_eq!(buffer.screen().cursor(), (0, 3));
    let cells = cells_of(&buffer, 0);
    assert_eq!(cells[0], ('\u{1100}', "\u{1161}".to_string()));
    assert_eq!(cells[1].0, '\u{0}');
    assert_eq!(cells[2].0, 'a');
    assert_eq!(buffer.screen().screen_lines()[0], "\u{1100}\u{1161}a");
}

#[test]
fn a_flag_and_a_variation_selector_extract_unchanged() {
    let mut buffer = TerminalBuffer::new(10, 1);
    // Regional indicators U+1F1FA U+1F1F8 (a flag), then ❤ + VS16.
    let text = "\u{1f1fa}\u{1f1f8}\u{2764}\u{fe0f}.";
    feed(&mut buffer, text);
    assert_eq!(buffer.screen().screen_lines()[0], text);
    // ❤ is one column; its variation selector takes none.
    let cells = cells_of(&buffer, 0);
    let heart = cells
        .iter()
        .position(|(ch, _)| *ch == '\u{2764}')
        .expect("heart");
    assert_eq!(cells[heart].1, "\u{fe0f}");
    assert_eq!(cells[heart + 1].0, '.');
}

#[test]
fn a_wide_character_that_does_not_fit_wraps_whole_to_the_next_row() {
    let mut buffer = TerminalBuffer::new(5, 3);
    feed(&mut buffer, "abcd中e");
    // Only one column left: 中 goes to the next row rather than splitting.
    assert_eq!(buffer.screen().screen_lines()[0], "abcd");
    assert_eq!(buffer.screen().screen_lines()[1], "中e");
    let cells = cells_of(&buffer, 1);
    assert_eq!(cells[0].0, '中');
    assert_eq!(cells[1].0, '\u{0}');
    assert_eq!(cells[2].0, 'e');
}

#[test]
fn reflow_keeps_wide_characters_and_their_marks_whole() {
    let mut buffer = TerminalBuffer::new(8, 3);
    feed(&mut buffer, "ab中\u{0301}de\u{0301}文x");
    // Narrower than the line: it rewraps, and no wide character is split
    // across rows or loses its mark.
    buffer.screen_mut().resize(5, 3);
    let joined: String = buffer.screen().all_lines().concat();
    assert_eq!(joined, "ab中\u{0301}de\u{0301}文x");
    for row in buffer.screen().styled_lines() {
        if let Some(last) = row.last() {
            assert!(
                last.character == '\u{0}' || last.character.len_utf8() == 1 || {
                    use unicode_width::UnicodeWidthChar;
                    last.character.width() != Some(2)
                },
                "a wide character's lead was left at a row's end without its continuation: {row:?}"
            );
        }
    }
    // And back wider again, the original line.
    buffer.screen_mut().resize(12, 3);
    assert!(buffer
        .screen()
        .all_lines()
        .contains(&"ab中\u{0301}de\u{0301}文x".to_string()));
}

#[test]
fn search_finds_text_across_wide_characters_and_marks() {
    let mut buffer = TerminalBuffer::new(20, 1);
    feed(&mut buffer, "Status: 中文 café\u{0301}");
    let row = &buffer.screen().styled_lines()[0];
    let text = openxterm::term_screen::search_text(row);
    assert!(text.contains("中文"), "{text:?}");
    assert!(text.contains("cafe\u{0301}") || text.contains("café\u{0301}"));
    assert!(text.contains("status"));
    assert!(!text.contains('\u{0}'));
}

#[test]
fn selecting_one_half_of_a_wide_character_copies_it_once() {
    let mut buffer = TerminalBuffer::new(10, 1);
    feed(&mut buffer, "a中b");
    // Selection starting on the continuation half still copies the
    // character, once.
    assert_eq!(buffer.screen().text_in_range((0, 2), (0, 3)), "中b");
    assert_eq!(buffer.screen().text_in_range((0, 1), (0, 1)), "中");
}
