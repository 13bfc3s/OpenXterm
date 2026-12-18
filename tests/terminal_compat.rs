//! Deterministic terminal-application acceptance fixtures.
//!
//! Rather than spawning real programs on a PTY (which would depend on vim,
//! tmux, fzf, and less being installed on the test machine), these tests
//! feed the escape sequences those full-screen applications
//! characteristically emit and assert the resulting screen and mode state.
//! Together they exercise the alternate screen, cursor modes, mouse
//! reporting, bracketed paste, window resize, and clean exit that TUIs
//! depend on, in a reproducible way that needs no external tools.

use openxterm::term_screen::{encode_mouse_event, CursorStyle, MouseMode, TerminalBuffer};

fn feed(buffer: &mut TerminalBuffer, text: &str) {
    buffer.feed(text.as_bytes());
}

#[test]
fn vim_style_alternate_screen_preserves_the_primary_screen() {
    let mut buffer = TerminalBuffer::new(20, 3);
    feed(&mut buffer, "$ vim notes.txt");

    // Enter the alternate screen (what vim/less do on startup) and draw.
    feed(&mut buffer, "\x1b[?1049h");
    assert!(buffer.screen().alternate_screen_active());
    feed(&mut buffer, "\x1b[2J\x1b[H~ editing a file");
    assert_eq!(buffer.screen().screen_lines()[0], "~ editing a file");

    // Leaving the alternate screen restores the shell's screen, and the
    // editor's contents never leaked into scrollback.
    feed(&mut buffer, "\x1b[?1049l");
    assert!(!buffer.screen().alternate_screen_active());
    assert_eq!(buffer.screen().screen_lines()[0], "$ vim notes.txt");
    assert!(
        !buffer
            .screen()
            .all_lines()
            .iter()
            .any(|line| line.contains("editing a file")),
        "alternate-screen output must not enter scrollback"
    );
}

#[test]
fn vim_style_cursor_modes_toggle_keys_visibility_and_shape() {
    let mut buffer = TerminalBuffer::new(20, 3);

    // Application cursor keys (DECCKM) so arrows send the SS3 form.
    feed(&mut buffer, "\x1b[?1h");
    assert!(buffer.screen().application_cursor_keys());

    // Hide the cursor while redrawing, then show it again (DECTCEM).
    feed(&mut buffer, "\x1b[?25l");
    assert!(!buffer.screen().cursor_visible());
    feed(&mut buffer, "\x1b[?25h");
    assert!(buffer.screen().cursor_visible());

    // Steady bar cursor (DECSCUSR 6), as some editors request.
    feed(&mut buffer, "\x1b[6 q");
    assert_eq!(buffer.screen().cursor_style(), CursorStyle::Bar);

    // Reset to the CSI cursor-key form and a block cursor on exit.
    feed(&mut buffer, "\x1b[?1l\x1b[2 q");
    assert!(!buffer.screen().application_cursor_keys());
    assert_eq!(buffer.screen().cursor_style(), CursorStyle::Block);
}

#[test]
fn htop_style_mouse_reporting_enables_sgr_tracking() {
    let mut buffer = TerminalBuffer::new(20, 3);
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Off);

    // Button + drag tracking with SGR encoding (htop, tmux, vim).
    feed(&mut buffer, "\x1b[?1002h\x1b[?1006h");
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Drag);
    assert!(buffer.screen().sgr_mouse());

    // A left-button press at row 2, column 5 encodes in SGR form.
    assert_eq!(
        encode_mouse_event(0, 4, 1, true, true),
        b"\x1b[<0;5;2M".to_vec()
    );

    // Disabling tracking returns to no reporting on exit.
    feed(&mut buffer, "\x1b[?1002l\x1b[?1006l");
    assert_eq!(buffer.screen().mouse_mode(), MouseMode::Off);
    assert!(!buffer.screen().sgr_mouse());
}

#[test]
fn fzf_style_bracketed_paste_mode_toggles() {
    let mut buffer = TerminalBuffer::new(20, 3);

    feed(&mut buffer, "\x1b[?2004h");
    assert!(buffer.screen().bracketed_paste());
    feed(&mut buffer, "\x1b[?2004l");
    assert!(!buffer.screen().bracketed_paste());
}

#[test]
fn window_resize_during_a_full_screen_app_keeps_the_grid_consistent() {
    let mut buffer = TerminalBuffer::new(20, 5);
    feed(
        &mut buffer,
        "\x1b[2J\x1b[Hrow one\r\nrow two\r\nrow three\r\nrow four",
    );

    // SIGWINCH shrinks then grows the window.
    buffer.screen_mut().resize(12, 2);
    assert_eq!((buffer.screen().rows(), buffer.screen().cols()), (2, 12));
    let (crow, ccol) = buffer.screen().cursor();
    assert!(
        crow < 2 && ccol <= 12,
        "cursor {crow},{ccol} must stay on the resized grid"
    );

    buffer.screen_mut().resize(30, 4);
    assert_eq!((buffer.screen().rows(), buffer.screen().cols()), (4, 30));

    // The application keeps drawing at an absolute position uncorrupted.
    feed(&mut buffer, "\x1b[4;1Hredrawn footer");
    assert_eq!(buffer.screen().screen_lines()[3], "redrawn footer");
}

#[test]
fn accented_output_round_trips_through_the_screen_model() {
    // A program printing decomposed UTF-8 (base letters plus combining
    // marks) must extract back to the same bytes it wrote.
    let mut buffer = TerminalBuffer::new(40, 2);
    let source = "café \u{0928}\u{094d} résumé"; // Latin + Devanagari + more
    feed(&mut buffer, source);
    assert_eq!(buffer.screen().screen_lines()[0], source);
}
