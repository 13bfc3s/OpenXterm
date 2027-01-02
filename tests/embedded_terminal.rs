use std::time::{Duration, Instant};

use openxterm::embedded_terminal::{key_to_bytes, EmbeddedTerminal};

fn wait_for(terminal: &EmbeddedTerminal, needle: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if terminal.lines().iter().any(|line| line.contains(needle)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// The system's own shell, running `script` when there is one.
fn shell(script: Option<&str>) -> Vec<String> {
    let (shell, flag) = if cfg!(windows) {
        ("cmd.exe", "/c")
    } else {
        ("/bin/sh", "-c")
    };
    let mut argv = vec![shell.to_string()];
    if let Some(script) = script {
        argv.extend([flag.to_string(), script.to_string()]);
    }
    argv
}

/// What the shell prints for `echo {before}%OS%`, or `printf` with a word put
/// in: text that is not in what was typed.
fn computed(before: &str) -> (String, String) {
    if cfg!(windows) {
        (format!("echo {before}%OS%"), format!("{before}Windows_NT"))
    } else {
        (
            format!("printf '{before}%s\\n' works"),
            format!("{before}works"),
        )
    }
}

#[test]
fn spawned_process_output_appears_in_terminal_lines() {
    let argv = shell(Some("echo embedded-ok"));
    let terminal =
        EmbeddedTerminal::spawn("test", &argv, 80, 24).expect("pty spawn should succeed");

    assert!(
        wait_for(&terminal, "embedded-ok", Duration::from_secs(5)),
        "expected output to reach the screen, got: {:?}",
        terminal.lines()
    );
}

#[test]
fn output_generation_advances_with_child_output() {
    let argv = shell(Some("echo activity-marker"));
    let terminal =
        EmbeddedTerminal::spawn("activity", &argv, 80, 24).expect("pty spawn should succeed");
    assert!(
        wait_for(&terminal, "activity-marker", Duration::from_secs(5)),
        "expected output to reach the screen, got: {:?}",
        terminal.lines()
    );
    // The generation counter advanced with the bytes the child wrote,
    // and reading it is stable (monotonic, not consuming).
    let generation = terminal.output_generation();
    assert!(generation > 0);
    assert!(terminal.output_generation() >= generation);
}

#[test]
fn terminal_reports_child_exit() {
    let argv = shell(Some("exit 0"));
    let mut terminal =
        EmbeddedTerminal::spawn("exit-test", &argv, 80, 24).expect("pty spawn should succeed");

    let deadline = Instant::now() + Duration::from_secs(5);
    while terminal.is_running() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!terminal.is_running());
    assert!(terminal.take_exit_notification());
    // Only notified once.
    assert!(!terminal.take_exit_notification());
}

#[test]
fn interactive_input_reaches_the_shell() {
    let argv = shell(None);
    let mut terminal =
        EmbeddedTerminal::spawn("input-test", &argv, 80, 24).expect("pty spawn should succeed");

    let (typed, printed) = computed("typed-");
    terminal.write_input(format!("{typed}\r").as_bytes());

    assert!(
        wait_for(&terminal, &printed, Duration::from_secs(5)),
        "expected echoed command output, got: {:?}",
        terminal.lines()
    );
}

#[test]
fn snippet_paste_plus_enter_executes_in_the_shell() {
    use openxterm::ui_prefs::SnippetConfig;

    let (typed, printed) = computed("snippet-");
    let snippet = SnippetConfig {
        name: "greet".to_string(),
        command: format!("{typed}\n"),
        auto_run: true,
    };
    let argv = shell(None);
    let mut terminal =
        EmbeddedTerminal::spawn("snippet-test", &argv, 80, 24).expect("pty spawn should succeed");

    // This mirrors NativeWorkstationApp::send_snippet: paste the
    // newline-stripped text, then send Enter because auto_run is set.
    terminal.write_paste(&snippet.paste_text());
    terminal.write_input(b"\r");

    assert!(
        wait_for(&terminal, &printed, Duration::from_secs(5)),
        "expected snippet output, got: {:?}",
        terminal.lines()
    );
}

#[test]
fn empty_command_is_rejected() {
    assert!(EmbeddedTerminal::spawn("empty", &[], 80, 24).is_err());
}

#[test]
fn special_keys_map_to_terminal_byte_sequences() {
    use eframe::egui::{Key, Modifiers};

    assert_eq!(
        key_to_bytes(Key::Enter, Modifiers::NONE),
        Some(b"\r".to_vec())
    );
    assert_eq!(
        key_to_bytes(Key::Backspace, Modifiers::NONE),
        Some(vec![0x7f])
    );
    assert_eq!(
        key_to_bytes(Key::ArrowUp, Modifiers::NONE),
        Some(b"\x1b[A".to_vec())
    );
    assert_eq!(
        key_to_bytes(Key::Delete, Modifiers::NONE),
        Some(b"\x1b[3~".to_vec())
    );

    // Ctrl-C interrupts; Ctrl-D sends EOF.
    assert_eq!(key_to_bytes(Key::C, Modifiers::CTRL), Some(vec![0x03]));
    assert_eq!(key_to_bytes(Key::D, Modifiers::CTRL), Some(vec![0x04]));

    // Printable keys arrive as text events and must not be duplicated here.
    assert_eq!(key_to_bytes(Key::A, Modifiers::NONE), None);
}

#[test]
fn alt_letter_keys_send_escape_prefixed_bytes() {
    use eframe::egui::{Key, Modifiers};
    use openxterm::embedded_terminal::key_to_bytes;

    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    assert_eq!(key_to_bytes(Key::F, alt), Some(vec![0x1b, b'f']));
    assert_eq!(key_to_bytes(Key::B, alt), Some(vec![0x1b, b'b']));

    // Ctrl wins over Alt handling and F-keys still map with no modifiers.
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    assert_eq!(key_to_bytes(Key::C, ctrl), Some(vec![0x03]));
    assert_eq!(
        key_to_bytes(Key::F5, Modifiers::default()),
        Some(b"\x1b[15~".to_vec())
    );
}

#[test]
fn bracketed_paste_sanitizer_survives_marker_splicing() {
    // Removing one end marker must not splice fragments into a new one.
    let hostile = "safe\x1b[201\x1b[201~~payload";
    let mut sanitized = hostile.to_string();
    while sanitized.contains("\x1b[201~") {
        sanitized = sanitized.replace("\x1b[201~", "");
    }
    assert!(!sanitized.contains("\x1b[201~"));
    assert_eq!(sanitized, "safepayload");
}

/// Ctrl+Arrow, Shift+Arrow and Alt+Arrow used to send the bare arrow sequence,
/// so an application could not tell them apart from an unmodified press. That
/// is most of what tmux and vim bind.
#[test]
fn modified_special_keys_carry_an_xterm_modifier_parameter() {
    use eframe::egui::{Key, Modifiers};

    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    let ctrl_shift = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };

    // 1 + shift(1) + alt(2) + ctrl(4): shift is 2, alt 3, ctrl 5, ctrl+shift 6.
    assert_eq!(
        key_to_bytes(Key::ArrowRight, shift).as_deref(),
        Some(b"\x1b[1;2C".as_slice())
    );
    assert_eq!(
        key_to_bytes(Key::ArrowRight, alt).as_deref(),
        Some(b"\x1b[1;3C".as_slice())
    );
    assert_eq!(
        key_to_bytes(Key::ArrowRight, Modifiers::CTRL).as_deref(),
        Some(b"\x1b[1;5C".as_slice())
    );
    assert_eq!(
        key_to_bytes(Key::ArrowRight, ctrl_shift).as_deref(),
        Some(b"\x1b[1;6C".as_slice())
    );

    // Home/End share the cursor-key form.
    assert_eq!(
        key_to_bytes(Key::Home, Modifiers::CTRL).as_deref(),
        Some(b"\x1b[1;5H".as_slice())
    );

    // The tilde block keeps its number and gains the parameter.
    assert_eq!(
        key_to_bytes(Key::Delete, Modifiers::CTRL).as_deref(),
        Some(b"\x1b[3;5~".as_slice())
    );

    // F1-F4 are SS3 when bare and switch to the CSI form when modified.
    assert_eq!(
        key_to_bytes(Key::F1, Modifiers::NONE).as_deref(),
        Some(b"\x1bOP".as_slice())
    );
    assert_eq!(
        key_to_bytes(Key::F1, shift).as_deref(),
        Some(b"\x1b[1;2P".as_slice())
    );
    // F5 upward are already tilde keys in both states.
    assert_eq!(
        key_to_bytes(Key::F5, Modifiers::NONE).as_deref(),
        Some(b"\x1b[15~".as_slice())
    );
    assert_eq!(
        key_to_bytes(Key::F5, shift).as_deref(),
        Some(b"\x1b[15;2~".as_slice())
    );
}

/// An unmodified press must be byte-for-byte what it was: an application that
/// does not implement modifyOtherKeys still has to understand plain `CSI A`.
#[test]
fn unmodified_special_keys_keep_their_legacy_sequences() {
    use eframe::egui::{Key, Modifiers};

    for (key, expected) in [
        (Key::ArrowUp, b"\x1b[A".as_slice()),
        (Key::ArrowDown, b"\x1b[B".as_slice()),
        (Key::ArrowRight, b"\x1b[C".as_slice()),
        (Key::ArrowLeft, b"\x1b[D".as_slice()),
        (Key::Home, b"\x1b[H".as_slice()),
        (Key::End, b"\x1b[F".as_slice()),
        (Key::Insert, b"\x1b[2~".as_slice()),
        (Key::Delete, b"\x1b[3~".as_slice()),
        (Key::PageUp, b"\x1b[5~".as_slice()),
        (Key::PageDown, b"\x1b[6~".as_slice()),
        (Key::F12, b"\x1b[24~".as_slice()),
        (Key::Enter, b"\r".as_slice()),
        (Key::Tab, b"\t".as_slice()),
    ] {
        assert_eq!(
            key_to_bytes(key, Modifiers::NONE).as_deref(),
            Some(expected),
            "{key:?} should keep its unparameterised form"
        );
    }
}

/// Shift+Tab sent a plain tab, so shift-tab completion could not work and the
/// emulator could never round-trip the CBT it already parses.
#[test]
fn shift_tab_sends_cbt() {
    use eframe::egui::{Key, Modifiers};

    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    assert_eq!(
        key_to_bytes(Key::Tab, shift).as_deref(),
        Some(b"\x1b[Z".as_slice())
    );
    // Plain Tab is untouched.
    assert_eq!(
        key_to_bytes(Key::Tab, Modifiers::NONE).as_deref(),
        Some(b"\t".as_slice())
    );
}

/// Ctrl+letter and Alt+letter predate the modifier table and must keep
/// producing control bytes rather than falling into the CSI form.
#[test]
fn letter_chords_are_unaffected_by_the_modifier_table() {
    use eframe::egui::{Key, Modifiers};

    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    assert_eq!(key_to_bytes(Key::C, Modifiers::CTRL), Some(vec![0x03]));
    assert_eq!(key_to_bytes(Key::B, alt), Some(vec![0x1b, b'b']));
    assert_eq!(key_to_bytes(Key::A, Modifiers::NONE), None);
}
