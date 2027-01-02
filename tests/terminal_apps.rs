//! Real-application terminal compatibility, driven through an actual
//! pseudo-terminal.
//!
//! `docs/development/testing.md` calls the emulator "a core product risk" and
//! specifies this gate: exercise `vim`, `nano`, `htop`, `tmux` and `less`
//! through a real pty and compare screen state. Nothing implemented it.
//! `tests/terminal_compat.rs` hand-feeds escape strings those programs
//! characteristically emit and says so in its own header, which is why a run of
//! defects in the parser and the input path stayed green in CI.
//!
//! What this file covers: alternate screen enter and restore, redraw after a
//! resize while an application owns the screen, paging, a full-screen editor
//! rendering typed Unicode, and a nested alternate screen under tmux.
//!
//! What it does not cover yet, from that same table: `ssh` against a
//! controlled server, `git` through its pager, and the stress commands with
//! measured baselines. Those are tracked in the effort spec.
//!
//! A missing binary skips the test and says so on stderr. It never passes
//! quietly — `tests/packaging_deb.rs` turns into a silent no-op without
//! `dpkg-deb`, and a green run there cannot be told apart from a skipped one.

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use openxterm::embedded_terminal::EmbeddedTerminal;

/// Real programs redraw on their own schedule, so every wait is generous.
const SETTLE: Duration = Duration::from_secs(20);

/// Resolve a program on `PATH`, or `None`.
fn find(binary: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(binary))
            .find(|candidate| candidate.is_file())
    })
}

/// `Some(path)` when the program is installed. Otherwise prints why the test is
/// being skipped and returns `None`, so a skip is visible in the log rather than
/// looking like a pass.
///
/// With `OPENXTERM_REQUIRE_COMPAT_TOOLS` set, a missing program fails instead.
/// CI sets it: a skip that nobody notices is how a gate quietly stops being
/// one, and this whole file exists because that already happened once.
fn require(binary: &str) -> Option<PathBuf> {
    let found = find(binary);
    if found.is_none() {
        if std::env::var_os("OPENXTERM_REQUIRE_COMPAT_TOOLS").is_some() {
            panic!(
                "{binary} is not installed, and OPENXTERM_REQUIRE_COMPAT_TOOLS demands the \
                 compatibility fixtures be present"
            );
        }
        eprintln!("SKIP: {binary} is not installed; install it to run this compatibility test");
    }
    found
}

/// Wait until `predicate` holds against the screen, then return true.
fn wait_until(
    terminal: &EmbeddedTerminal,
    what: &str,
    predicate: impl Fn(&[String]) -> bool,
) -> bool {
    let deadline = Instant::now() + SETTLE;
    while Instant::now() < deadline {
        if predicate(&terminal.lines()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    eprintln!(
        "timed out waiting for {what}; screen was:\n{:#?}",
        terminal.lines()
    );
    false
}

fn wait_for_text(terminal: &EmbeddedTerminal, needle: &str) -> bool {
    wait_until(terminal, &format!("text {needle:?}"), |lines| {
        lines.iter().any(|line| line.contains(needle))
    })
}

/// Wait for the application to take the alternate screen. A full-screen
/// program that never does is the single most load-bearing thing here: without
/// it vim and less would scribble over the scrollback.
fn wait_for_alternate_screen(terminal: &EmbeddedTerminal, active: bool) -> bool {
    let deadline = Instant::now() + SETTLE;
    while Instant::now() < deadline {
        if terminal.alternate_screen_active() == active {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    eprintln!(
        "timed out waiting for alternate_screen_active == {active}; it was {}",
        terminal.alternate_screen_active()
    );
    false
}

fn wait_for_exit(terminal: &mut EmbeddedTerminal) -> bool {
    let deadline = Instant::now() + SETTLE;
    while Instant::now() < deadline {
        if !terminal.is_running() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    eprintln!(
        "the program did not exit; screen was:\n{:#?}",
        terminal.lines()
    );
    false
}

/// A scratch file that removes itself. Named by pid and label so parallel test
/// threads cannot collide.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str, contents: &str) -> Self {
        // Short: vim stops to ask for a key when its line about the file does
        // not fit, and macOS gives every user a long folder of their own.
        let temp = if cfg!(target_os = "macos") {
            PathBuf::from("/private/tmp")
        } else {
            std::env::temp_dir()
        };
        let path = temp.join(format!(
            "openxterm-compat-{}-{label}.txt",
            std::process::id()
        ));
        let mut file = std::fs::File::create(&path).expect("scratch file should be creatable");
        file.write_all(contents.as_bytes())
            .expect("scratch file should be writable");
        Self(path)
    }

    fn arg(&self) -> String {
        self.0.display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn spawn(label: &str, argv: Vec<String>, cols: usize, rows: usize) -> EmbeddedTerminal {
    EmbeddedTerminal::spawn(label, &argv, cols, rows).expect("pty spawn should succeed")
}

fn spawn_with_locale(
    label: &str,
    argv: Vec<String>,
    locale: &str,
    cols: usize,
    rows: usize,
) -> EmbeddedTerminal {
    let envs = vec![
        ("LC_ALL".to_string(), locale.to_string()),
        ("LANG".to_string(), locale.to_string()),
    ];
    EmbeddedTerminal::spawn_with_env(label, &argv, &envs, cols, rows, None)
        .expect("pty spawn should succeed")
}

/// A UTF-8 locale installed on this machine, if any.
///
/// Needed because a program decodes its input according to the locale, not
/// according to what the terminal can render: with `LC_CTYPE=POSIX` vim reads
/// UTF-8 bytes as latin1 and the buffer never receives the characters at all.
/// Test containers frequently ship no UTF-8 locale, so this is discovered
/// rather than assumed.
fn utf8_locale() -> Option<String> {
    let listed = std::process::Command::new("locale")
        .arg("-a")
        .output()
        .ok()?;
    let names = String::from_utf8_lossy(&listed.stdout);
    let preferred = ["C.utf8", "C.UTF-8", "en_US.utf8", "en_US.UTF-8"];
    for candidate in preferred {
        if names.lines().any(|line| line.trim() == candidate) {
            return Some(candidate.to_string());
        }
    }
    names
        .lines()
        .map(str::trim)
        .find(|line| {
            let lowered = line.to_ascii_lowercase();
            lowered.ends_with(".utf8") || lowered.ends_with(".utf-8")
        })
        .map(str::to_string)
}

/// `vim` takes the alternate screen, renders what is typed into it, and gives
/// the primary screen back on exit. Losing the restore is how an editor session
/// ends up having eaten the user's scrollback.
#[test]
fn vim_takes_the_alternate_screen_and_gives_it_back() {
    let Some(vim) = require("vim") else { return };
    let file = Scratch::new("vim-alt", "first line\nsecond line\n");

    // -u NONE skips any vimrc, -n disables the swap file: the test must not
    // depend on the machine's vim configuration.
    let mut terminal = spawn(
        "vim",
        vec![
            vim.display().to_string(),
            "-u".to_string(),
            "NONE".to_string(),
            "-n".to_string(),
            file.arg(),
        ],
        80,
        24,
    );

    assert!(
        wait_for_text(&terminal, "first line"),
        "vim should render the file it opened"
    );
    assert!(
        wait_for_alternate_screen(&terminal, true),
        "a full-screen editor must own the alternate screen"
    );

    terminal.write_input(b":q!\r");
    assert!(wait_for_exit(&mut terminal), "vim should quit on :q!");
    assert!(
        wait_for_alternate_screen(&terminal, false),
        "leaving vim must restore the primary screen"
    );
}

/// Unicode typed into a full-screen editor has to come back out of the screen
/// model with its cells intact — combining marks, an arrow, and two wide CJK
/// glyphs.
#[test]
fn vim_renders_unicode_typed_into_it() {
    let Some(vim) = require("vim") else { return };
    let Some(locale) = utf8_locale() else {
        eprintln!("SKIP: no UTF-8 locale is installed, so vim cannot decode UTF-8 input");
        return;
    };
    let file = Scratch::new("vim-unicode", "");
    let mut terminal = spawn_with_locale(
        "vim",
        vec![
            vim.display().to_string(),
            "-u".to_string(),
            "NONE".to_string(),
            "-n".to_string(),
            file.arg(),
        ],
        &locale,
        80,
        24,
    );
    assert!(
        wait_for_alternate_screen(&terminal, true),
        "vim should reach its own screen before input is sent"
    );
    // Wait for the status line before typing: vim discards input sent while it
    // is still starting up, which makes this flaky rather than failing.
    assert!(
        wait_for_text(&terminal, "0 lines"),
        "vim should finish opening the empty file before input is sent"
    );

    // Insert mode, then a string that exercises accents, an arrow from the
    // symbol ranges, and wide characters.
    terminal.write_input("iresume\u{301} \u{2192} \u{4e16}\u{754c}".as_bytes());
    assert!(
        wait_for_text(&terminal, "\u{4e16}\u{754c}"),
        "wide characters typed into vim should render"
    );
    assert!(
        wait_for_text(&terminal, "\u{2192}"),
        "an arrow typed into vim should render"
    );

    terminal.write_input(b"\x1b:q!\r");
    assert!(wait_for_exit(&mut terminal), "vim should quit");
}

/// A resize while an application owns the screen has to reach it and provoke a
/// redraw. The pty size change is the part the emulator owns.
#[test]
fn vim_redraws_after_the_terminal_is_resized() {
    let Some(vim) = require("vim") else { return };
    let file = Scratch::new("vim-resize", "resize marker\n");
    let mut terminal = spawn(
        "vim",
        vec![
            vim.display().to_string(),
            "-u".to_string(),
            "NONE".to_string(),
            "-n".to_string(),
            file.arg(),
        ],
        80,
        24,
    );
    assert!(
        wait_for_text(&terminal, "resize marker"),
        "vim should start"
    );
    assert_eq!(terminal.size(), (80, 24));

    terminal.resize(100, 30);
    assert_eq!(
        terminal.size(),
        (100, 30),
        "the emulator should adopt the new size"
    );
    assert!(
        wait_until(&terminal, "a redraw at the new height", |lines| {
            lines.len() >= 30 && lines.iter().any(|line| line.contains("resize marker"))
        }),
        "vim should redraw its buffer at the new size"
    );

    terminal.write_input(b":q!\r");
    assert!(wait_for_exit(&mut terminal), "vim should quit");
}

/// `less` pages, searches, and hands the screen back. This is the alternate
/// screen path most likely to be used over a slow connection.
#[test]
fn less_pages_a_file_and_restores_the_screen_on_quit() {
    let Some(less) = require("less") else { return };
    let body: String = (1..=400).map(|n| format!("catalogue line {n}\n")).collect();
    let file = Scratch::new("less-page", &body);

    let mut terminal = spawn("less", vec![less.display().to_string(), file.arg()], 80, 24);
    assert!(
        wait_for_text(&terminal, "catalogue line 1"),
        "less should render the head of the file"
    );
    assert!(
        wait_for_alternate_screen(&terminal, true),
        "less should own the alternate screen"
    );

    // Page forward until a line only reachable by paging is on screen.
    terminal.write_input(b" ");
    assert!(
        wait_for_text(&terminal, "catalogue line 30"),
        "space should page forward"
    );

    // Search, which is the other half of what the test plan asks of less.
    terminal.write_input(b"/catalogue line 380\r");
    assert!(
        wait_for_text(&terminal, "catalogue line 380"),
        "less should find a line further down the file"
    );

    terminal.write_input(b"q");
    assert!(wait_for_exit(&mut terminal), "less should quit on q");
    assert!(
        wait_for_alternate_screen(&terminal, false),
        "leaving less must restore the primary screen"
    );
}

/// `nano` draws its control-key legend along the bottom. It is the cheapest
/// real check that an ncurses-style full-screen layout lands where it should.
#[test]
fn nano_renders_its_control_key_legend() {
    let Some(nano) = require("nano") else { return };
    let file = Scratch::new("nano-legend", "editable\n");
    let mut terminal = spawn("nano", vec![nano.display().to_string(), file.arg()], 80, 24);

    assert!(
        wait_for_text(&terminal, "editable"),
        "nano should render the file it opened"
    );
    assert!(
        wait_until(&terminal, "nano's shortcut legend", |lines| {
            lines.iter().any(|line| line.contains("^X"))
        }),
        "nano should draw its control-key legend"
    );

    // Ctrl+X exits; the file is unmodified so nothing prompts.
    terminal.write_input(&[0x18]);
    assert!(wait_for_exit(&mut terminal), "Ctrl+X should exit nano");
}

/// tmux runs a full-screen program inside a full-screen program, so the
/// alternate screen has to nest. A private socket keeps this off any tmux
/// server the developer happens to be running.
#[test]
fn tmux_nests_an_alternate_screen_inside_its_own() {
    let Some(tmux) = require("tmux") else { return };
    let Some(less) = find("less") else {
        eprintln!("SKIP: tmux nesting test needs less as the inner program");
        return;
    };
    let body: String = (1..=400).map(|n| format!("nested line {n}\n")).collect();
    let file = Scratch::new("tmux-nested", &body);
    let socket = format!("openxterm-compat-{}", std::process::id());

    let mut terminal = spawn(
        "tmux",
        vec![
            tmux.display().to_string(),
            // No config, so a developer's ~/.tmux.conf cannot change the result.
            "-f".to_string(),
            "/dev/null".to_string(),
            "-L".to_string(),
            socket.clone(),
            "new-session".to_string(),
            format!("{} {}", less.display(), file.arg()),
        ],
        80,
        24,
    );

    assert!(
        wait_for_text(&terminal, "nested line 1"),
        "tmux should start and run the inner program"
    );
    assert!(
        wait_for_alternate_screen(&terminal, true),
        "tmux itself takes the alternate screen"
    );
    // Paging inside the inner program proves input reaches through both layers.
    terminal.write_input(b" ");
    assert!(
        wait_for_text(&terminal, "nested line 30"),
        "input should reach the program running inside tmux"
    );

    // Quit the inner program, which ends the session and so tmux with it.
    terminal.write_input(b"q");
    let exited = wait_for_exit(&mut terminal);

    // Kill the server whether or not the client exited cleanly, so a failure
    // here cannot leave a process behind.
    let _ = std::process::Command::new(&tmux)
        .args(["-L", &socket, "kill-server"])
        .output();

    assert!(exited, "tmux should exit when its last session ends");
    assert!(
        wait_for_alternate_screen(&terminal, false),
        "leaving tmux must restore the primary screen"
    );
}

/// `htop` is the test plan's colour and function-key case. It is not installed
/// in every environment, so this skips loudly rather than failing.
#[test]
fn htop_renders_a_full_screen_ui() {
    let Some(htop) = require("htop") else { return };
    let mut terminal = spawn("htop", vec![htop.display().to_string()], 100, 30);

    assert!(
        wait_for_alternate_screen(&terminal, true),
        "htop should own the alternate screen"
    );
    assert!(
        wait_until(&terminal, "htop's process table", |lines| {
            lines.iter().any(|line| line.contains("PID"))
        }),
        "htop should draw its process table header"
    );

    // q quits.
    terminal.write_input(b"q");
    assert!(wait_for_exit(&mut terminal), "htop should quit on q");
    assert!(
        wait_for_alternate_screen(&terminal, false),
        "leaving htop must restore the primary screen"
    );
}
