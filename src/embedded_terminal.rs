//! An embedded terminal: a child process on a PTY feeding a [`TermScreen`].
//!
//! A background thread pumps PTY output into a shared [`TerminalBuffer`];
//! the GUI reads rendered lines and writes keyboard input back.

use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};

use crate::controllers::session_log;
use crate::term_screen::{Cell, MouseMode, TerminalBuffer};
use crate::terminal_history::{HistoryLog, HistoryTarget};

/// What the reader threads call when a terminal has something new to show:
/// output arrived, or the child's side closed. Set once by the UI.
type OutputWaker = Box<dyn Fn() + Send + Sync>;

static OUTPUT_WAKER: std::sync::OnceLock<OutputWaker> = std::sync::OnceLock::new();

/// Register the function reader threads call when there is new output to draw
/// (the UI passes its repaint request). Only the first registration takes
/// effect; there is one window.
///
/// This is what lets an idle window stay idle. Without it the UI had to poll —
/// redrawing every terminal twenty times a second whether or not a byte had
/// arrived — to notice output promptly.
pub fn set_output_waker(waker: impl Fn() + Send + Sync + 'static) {
    let _ = OUTPUT_WAKER.set(Box::new(waker));
}

pub(crate) fn wake_output() {
    if let Some(waker) = OUTPUT_WAKER.get() {
        waker();
    }
}

enum Transport {
    Direct {
        writer: Box<dyn Write + Send>,
        master: Box<dyn MasterPty + Send>,
        child: Box<dyn portable_pty::Child + Send + Sync>,
        killer: Box<dyn ChildKiller + Send + Sync>,
    },
    Persistent {
        client: crate::persistent_shell::Client,
        ended: Arc<std::sync::atomic::AtomicBool>,
    },
}
impl Write for Transport {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        match self {
            Self::Direct { writer, .. } => writer.write(data),
            Self::Persistent { client, .. } => client.write(data),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Direct { writer, .. } => writer.flush(),
            Self::Persistent { client, .. } => client.flush(),
        }
    }
}

pub struct EmbeddedTerminal {
    title: String,
    buffer: Arc<Mutex<TerminalBuffer>>,
    writer: Transport,
    exit_reported: bool,
    /// The child's exit code, once it has ended.
    exit_code: Option<u32>,
    /// The argv[0] the child was started with, to read its exit code by.
    program: String,
    /// Bytes the child has written so far, advanced by the reader thread.
    /// A cheap monotonic generation for "has output arrived since X"
    /// checks (background-tab activity indicators).
    output_bytes: Arc<std::sync::atomic::AtomicU64>,
    /// Holds back width changes until a drag pauses; see
    /// `controllers::resize_settle`.
    resize_settle: crate::controllers::resize_settle::ResizeSettle,
}

impl EmbeddedTerminal {
    pub fn persistent(
        title: &str,
        shell: &str,
        cwd: Option<&std::path::Path>,
        saved: Option<u64>,
        key: Option<&crate::recovery::RecoveryKey>,
    ) -> io::Result<Self> {
        let client = crate::persistent_shell::Client::connect(saved, shell, cwd, key)?;
        let mut reader = client.socket.try_clone()?;
        reader.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
        let mut hello = [0; 12];
        reader.read_exact(&mut hello)?;

        if &hello[..4] != b"OX01" {
            return Err(io::Error::other("unsupported session protocol"));
        }
        let cols = u16::from_be_bytes([hello[4], hello[5]]) as usize;
        let rows = u16::from_be_bytes([hello[6], hello[7]]) as usize;
        let len = u32::from_be_bytes([hello[8], hello[9], hello[10], hello[11]]) as usize;
        if !(1..=512).contains(&cols) || !(1..=256).contains(&rows) || len > 4 * 1024 * 1024 {
            return Err(io::Error::other(
                "invalid session dimensions or initial screen",
            ));
        }
        // Restore at the daemon's size before the first GUI resize can reflow it.
        let mut initial = vec![0; len];
        reader.read_exact(&mut initial)?;
        reader.set_read_timeout(None)?;
        let mut terminal = TerminalBuffer::new(cols, rows);
        terminal.feed(&initial);
        let buffer = Arc::new(Mutex::new(terminal));
        let output_bytes = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let ended = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let writer = Transport::Persistent {
            client,
            ended: ended.clone(),
        };
        let screen = buffer.clone();
        let counter = output_bytes.clone();
        std::thread::spawn(move || {
            let mut chunk = [0; 8192];
            while let Ok(n) = reader.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if let Ok(mut b) = screen.lock() {
                    b.feed(&chunk[..n]);
                }
                counter.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
                wake_output();
            }
            ended.store(true, std::sync::atomic::Ordering::Release);
            wake_output();
        });
        Ok(Self {
            title: title.into(),
            buffer,
            writer,
            exit_reported: false,
            exit_code: None,
            program: shell.into(),
            output_bytes,
            resize_settle: Default::default(),
        })
    }

    pub fn recovery_id(&self) -> Option<u64> {
        match &self.writer {
            Transport::Persistent { client, .. } => Some(client.id),
            _ => None,
        }
    }

    pub fn end_persistent_session(&mut self) {
        if let Transport::Persistent { client, .. } = &mut self.writer {
            client.close();
        }
    }

    /// Spawn `argv` (program plus arguments) on a new PTY of the given size.
    pub fn spawn(
        title: impl Into<String>,
        argv: &[String],
        cols: usize,
        rows: usize,
    ) -> io::Result<Self> {
        Self::spawn_with_env(title, argv, &[], cols, rows, None)
    }

    /// Like [`EmbeddedTerminal::spawn`], with extra environment variables
    /// set on the child (e.g. SSH_ASKPASS wiring for password sessions) and
    /// an optional on-disk history target. When set and the file opens
    /// successfully, the session is framed by start and end markers and its
    /// finalized scrollback lines, then its final screen, are appended to
    /// it; a failure to open history is non-fatal (the terminal still runs,
    /// just without logging).
    pub fn spawn_with_env(
        title: impl Into<String>,
        argv: &[String],
        envs: &[(String, String)],
        cols: usize,
        rows: usize,
        history: Option<HistoryTarget>,
    ) -> io::Result<Self> {
        Self::spawn_in(title, argv, envs, cols, rows, history, None)
    }

    /// Like [`EmbeddedTerminal::spawn_with_env`], starting the child in `cwd`.
    /// Saved local sessions use this to open in their own directory. A `cwd`
    /// that does not exist is rejected up front, because `portable-pty` would
    /// otherwise report it as an opaque spawn failure.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_in(
        title: impl Into<String>,
        argv: &[String],
        envs: &[(String, String)],
        cols: usize,
        rows: usize,
        history: Option<HistoryTarget>,
        cwd: Option<&std::path::Path>,
    ) -> io::Result<Self> {
        if let Some(cwd) = cwd {
            if !cwd.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("working directory '{}' is not a directory", cwd.display()),
                ));
            }
        }
        let program = argv
            .first()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "empty command"))?;

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows as u16,
                cols: cols as u16,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(to_io_error)?;

        let mut command = CommandBuilder::from_argv(
            crate::tab_group::launch_argv(argv)
                .into_iter()
                .map(Into::into)
                .collect(),
        );
        command.env("TERM", "xterm-256color");
        for (key, value) in envs {
            command.env(key, value);
        }
        if let Some(cwd) = cwd {
            command.cwd(cwd);
        }

        let child = pair.slave.spawn_command(command).map_err(to_io_error)?;
        let killer = child.clone_killer();
        drop(pair.slave);

        let writer = pair.master.take_writer().map_err(to_io_error)?;
        let mut reader = pair.master.try_clone_reader().map_err(to_io_error)?;

        let buffer = Arc::new(Mutex::new(TerminalBuffer::new(cols, rows)));
        // Open the history log before the reader thread starts; on success
        // arm recording so finalized lines are captured from the first byte.
        let mut history_log = match history {
            Some(target) => match HistoryLog::open(target.path, target.retention) {
                Ok(mut log) => {
                    if let Ok(mut buffer) = buffer.lock() {
                        buffer.screen_mut().set_record_history(true);
                    }
                    log.append_lines(&[session_log::start_marker(
                        &target.label,
                        &crate::terminal_history::local_now(),
                    )]);
                    Some((log, target.label))
                }
                Err(_) => None,
            },
            None => None,
        };
        let reader_buffer = Arc::clone(&buffer);
        let output_bytes = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let reader_output_bytes = Arc::clone(&output_bytes);
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => {
                        // Drain any newly finalized history lines while the
                        // buffer lock is held, then append them to disk
                        // outside the lock so I/O never stalls the parser.
                        let finalized = if let Ok(mut buffer) = reader_buffer.lock() {
                            buffer.feed(&chunk[..count]);
                            if history_log.is_some() {
                                buffer.screen_mut().take_pending_history()
                            } else {
                                Vec::new()
                            }
                        } else {
                            Vec::new()
                        };
                        reader_output_bytes
                            .fetch_add(count as u64, std::sync::atomic::Ordering::Relaxed);
                        wake_output();
                        if let Some((log, _)) = history_log.as_mut() {
                            log.append_lines(&finalized);
                        }
                    }
                }
            }
            // Close the session's log: the screen it ended on, which never
            // scrolled into scrollback, then the end marker.
            if let Some((mut log, label)) = history_log {
                let mut closing = match reader_buffer.lock() {
                    Ok(mut buffer) => {
                        let mut lines = buffer.screen_mut().take_pending_history();
                        lines.extend(session_log::final_screen(
                            buffer.screen().primary_screen_text(),
                        ));
                        lines
                    }
                    Err(_) => Vec::new(),
                };
                closing.push(session_log::end_marker(
                    &label,
                    &crate::terminal_history::local_now(),
                ));
                log.append_lines(&closing);
            }
            // The child's side closed: the pane has an exit to report.
            wake_output();
        });

        Ok(Self {
            title: title.into(),
            buffer,
            writer: Transport::Direct {
                writer,
                master: pair.master,
                child,
                killer,
            },
            exit_reported: false,
            exit_code: None,
            program: program.clone(),
            output_bytes,
            resize_settle: Default::default(),
        })
    }

    /// Total bytes of child output seen so far: a monotonic generation
    /// counter for activity indicators. Comparing two readings says
    /// whether the application produced output in between.
    pub fn output_generation(&self) -> u64 {
        self.output_bytes.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Tab label: the OSC 0/2 title the application set, falling back to
    /// the static spawn title.
    pub fn display_title(&self) -> String {
        self.buffer
            .lock()
            .ok()
            .and_then(|buffer| buffer.screen().title().map(ToString::to_string))
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| self.title.clone())
    }

    /// Scrollback plus live screen, oldest line first.
    pub fn lines(&self) -> Vec<String> {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().all_lines())
            .unwrap_or_default()
    }

    /// Scrollback plus live screen as styled cell rows, oldest first.
    pub fn styled_lines(&self) -> Vec<Vec<Cell>> {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().styled_lines())
            .unwrap_or_default()
    }

    /// Total line count (scrollback plus live screen).
    pub fn line_count(&self) -> usize {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().line_count())
            .unwrap_or(0)
    }

    /// A window of styled lines, avoiding a full-buffer clone per frame.
    pub fn styled_lines_range(&self, range: std::ops::Range<usize>) -> Vec<Vec<Cell>> {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().styled_lines_range(range))
            .unwrap_or_default()
    }

    pub fn cursor(&self) -> (usize, usize) {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().cursor())
            .unwrap_or((0, 0))
    }

    /// Cursor as (line index into [`EmbeddedTerminal::styled_lines`], column),
    /// or `None` while the application has hidden the cursor.
    pub fn visible_cursor_in_lines(&self) -> Option<(usize, usize)> {
        self.buffer
            .lock()
            .ok()
            .filter(|buffer| buffer.screen().cursor_visible())
            .map(|buffer| buffer.screen().cursor_in_all_lines())
    }

    /// The application's requested mouse reporting mode and whether SGR
    /// encoding is active.
    pub fn mouse_config(&self) -> (MouseMode, bool) {
        self.buffer
            .lock()
            .map(|buffer| (buffer.screen().mouse_mode(), buffer.screen().sgr_mouse()))
            .unwrap_or((MouseMode::Off, false))
    }

    /// Whether the application is on the alternate screen.
    pub fn alternate_screen_active(&self) -> bool {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().alternate_screen_active())
            .unwrap_or(false)
    }

    /// The DECSCUSR cursor shape requested by the application.
    pub fn cursor_style(&self) -> crate::term_screen::CursorStyle {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().cursor_style())
            .unwrap_or_default()
    }

    /// Lines evicted from scrollback so far (for selection index fixup).
    pub fn scrollback_evicted(&self) -> u64 {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().scrollback_evicted())
            .unwrap_or(0)
    }

    /// Monotonic count of terminal-bell rings; comparing two readings says
    /// whether the application rang the bell in between (visual bell).
    pub fn bell_generation(&self) -> u64 {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().bell_count())
            .unwrap_or(0)
    }

    /// Set how many scrollback lines this pane retains (clamped to the
    /// supported range); lowering it trims the oldest lines immediately.
    pub fn set_scrollback_limit(&mut self, limit: usize) {
        if let Ok(mut buffer) = self.buffer.lock() {
            buffer.screen_mut().set_max_scrollback(limit);
        }
    }

    /// Plain text between two (line, column) positions, for selection copy.
    pub fn text_in_range(&self, start: (usize, usize), end: (usize, usize)) -> String {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().text_in_range(start, end))
            .unwrap_or_default()
    }

    /// Set whether OSC 52 writes parsed after this point may be queued.
    pub fn set_osc52_write_allowed(&mut self, allowed: bool) {
        if let Ok(mut buffer) = self.buffer.lock() {
            buffer.screen_mut().set_osc52_write_allowed(allowed);
        }
    }

    /// Take text the application copied to the clipboard via OSC 52.
    pub fn take_clipboard(&mut self) -> Option<String> {
        self.buffer
            .lock()
            .ok()
            .and_then(|mut buffer| buffer.screen_mut().take_clipboard())
    }

    /// Take the working directory this pane's shell reported through OSC 7 since
    /// the last call, if any.
    pub fn take_reported_cwd(&mut self) -> Option<crate::term_screen::ReportedCwd> {
        self.buffer
            .lock()
            .ok()
            .and_then(|mut buffer| buffer.screen_mut().take_reported_cwd())
    }

    /// Answer pending terminal queries (cursor position reports, device
    /// attributes) by writing the queued replies back to the PTY.
    pub fn pump_responses(&mut self) {
        let responses = self
            .buffer
            .lock()
            .map(|mut buffer| buffer.screen_mut().take_responses())
            .unwrap_or_default();
        if !responses.is_empty() {
            self.write_input(&responses);
        }
    }

    pub fn write_input(&mut self, bytes: &[u8]) {
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    /// Send a translated key press, converting cursor-key CSI sequences
    /// to their SS3 form while DECCKM application cursor keys are active.
    pub fn write_key(&mut self, bytes: &[u8]) {
        let application = self
            .buffer
            .lock()
            .map(|buffer| buffer.screen().application_cursor_keys())
            .unwrap_or(false);
        if application && bytes.len() == 3 && bytes.starts_with(b"\x1b[") {
            if let b'A'..=b'D' | b'H' | b'F' = bytes[2] {
                return self.write_input(&[0x1b, b'O', bytes[2]]);
            }
        }
        self.write_input(bytes);
    }

    /// Whether the program in this terminal has turned on bracketed paste.
    pub fn bracketed_paste(&self) -> bool {
        self.buffer
            .lock()
            .map(|buffer| buffer.screen().bracketed_paste())
            .unwrap_or(false)
    }

    /// Send pasted text, honoring bracketed paste when the application
    /// enabled it. The end marker is stripped from the pasted content so a
    /// malicious clipboard cannot break out of the paste and inject keys.
    pub fn write_paste(&mut self, text: &str) {
        if self.bracketed_paste() {
            // Loop: removing a marker can splice surrounding fragments
            // into a new one (e.g. "\x1b[201" + marker + "~").
            let mut sanitized = text.to_string();
            while sanitized.contains("\x1b[201~") {
                sanitized = sanitized.replace("\x1b[201~", "");
            }
            let _ = self.writer.write_all(b"\x1b[200~");
            let _ = self.writer.write_all(sanitized.as_bytes());
            let _ = self.writer.write_all(b"\x1b[201~");
            let _ = self.writer.flush();
        } else {
            self.write_input(text.as_bytes());
        }
    }

    /// Drop the pane's scrollback, keeping the live screen. Returns the
    /// number of lines discarded.
    pub fn clear_scrollback(&mut self) -> usize {
        if let Transport::Persistent { client, .. } = &mut self.writer {
            client.clear();
        }
        self.buffer
            .lock()
            .map(|mut buffer| buffer.screen_mut().clear_scrollback())
            .unwrap_or(0)
    }

    /// Ask for the size the pane is drawn at, every frame. Height changes and
    /// the first size apply at once; a width change applies once the width
    /// has stopped changing (see `controllers::resize_settle`). Returns when a
    /// held-back width will be due, so the caller can schedule a frame for it.
    pub fn request_size(
        &mut self,
        cols: usize,
        rows: usize,
        now: std::time::Instant,
    ) -> Option<std::time::Instant> {
        if let Some((cols, rows)) = self.resize_settle.request((cols, rows), now) {
            self.resize(cols, rows);
        }
        if let Some((cols, rows)) = self.resize_settle.due(now) {
            self.resize(cols, rows);
        }
        self.resize_settle.next_deadline()
    }

    /// Apply a size to the screen and the PTY now.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        if let Ok(mut buffer) = self.buffer.lock() {
            if buffer.screen().cols() == cols && buffer.screen().rows() == rows {
                return;
            }
            buffer.screen_mut().resize(cols, rows);
        }
        let master = match &mut self.writer {
            Transport::Direct { master, .. } => master,
            Transport::Persistent { client, .. } => {
                let _ = client.resize(cols as u16, rows as u16);
                return;
            }
        };
        let _ = master.resize(PtySize {
            rows: rows as u16,
            cols: cols as u16,
            pixel_width: 0,
            pixel_height: 0,
        });
    }

    pub fn size(&self) -> (usize, usize) {
        self.buffer
            .lock()
            .map(|buffer| (buffer.screen().cols(), buffer.screen().rows()))
            .unwrap_or((80, 24))
    }

    /// Whether the child process is still running.
    pub fn is_running(&mut self) -> bool {
        let child = match &mut self.writer {
            Transport::Direct { child, .. } => child,
            Transport::Persistent { ended, .. } => {
                return !ended.load(std::sync::atomic::Ordering::Acquire)
            }
        };
        match child.try_wait() {
            Ok(None) => true,
            Ok(Some(status)) => {
                self.exit_code = Some(status.exit_code());
                false
            }
            Err(_) => false,
        }
    }

    /// Whether the child's exit has already been reported, so the pane is
    /// showing a finished session.
    pub fn has_ended(&self) -> bool {
        self.exit_reported
    }

    /// The child's exit code, once it has ended and been waited for.
    pub fn exit_code(&self) -> Option<u32> {
        self.exit_code
    }

    /// The program the child was started as (its argv[0]).
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Write `text` to the screen as if the child had printed it. Nothing
    /// reaches the pty; this is for OpenXterm's own notices in the pane.
    pub fn show_local(&mut self, text: &str) {
        if let Ok(mut buffer) = self.buffer.lock() {
            buffer.feed(text.as_bytes());
        }
    }

    /// True exactly once, the first time this is called after exit.
    pub fn take_exit_notification(&mut self) -> bool {
        if !self.exit_reported && !self.is_running() {
            self.exit_reported = true;
            return true;
        }
        false
    }
}

impl Drop for EmbeddedTerminal {
    fn drop(&mut self) {
        if let Transport::Direct { killer, .. } = &mut self.writer {
            let _ = killer.kill();
        }
    }
}

fn to_io_error(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(error.to_string())
}

/// Translate a non-text key press into the bytes a terminal expects.
///
/// Printable characters arrive as separate text events and must NOT be
/// handled here, or input would be doubled.
/// How a special key is spelled on the wire. `Final` keys end in a letter
/// (`CSI A` for Up, `SS3 P` for F1); `Tilde` keys carry a number and end in
/// `~` (`CSI 3 ~` for Delete).
#[derive(Clone, Copy)]
enum SpecialKey {
    Final(u8),
    Tilde(u8),
}

/// The xterm modifier parameter: 1 plus a bitmask of Shift (1), Alt (2) and
/// Ctrl (4). So Ctrl is 5, Shift is 2, Ctrl+Shift is 6.
///
/// A bare `1` means no modifier, and callers send the legacy unparameterised
/// form in that case — an application that does not understand
/// `CSI 1 ; 1 A` still understands `CSI A`.
fn xterm_modifier(modifiers: eframe::egui::Modifiers) -> u8 {
    1 + u8::from(modifiers.shift) + 2 * u8::from(modifiers.alt) + 4 * u8::from(modifiers.ctrl)
}

fn special_key(key: eframe::egui::Key) -> Option<SpecialKey> {
    use eframe::egui::Key;

    Some(match key {
        Key::ArrowUp => SpecialKey::Final(b'A'),
        Key::ArrowDown => SpecialKey::Final(b'B'),
        Key::ArrowRight => SpecialKey::Final(b'C'),
        Key::ArrowLeft => SpecialKey::Final(b'D'),
        Key::Home => SpecialKey::Final(b'H'),
        Key::End => SpecialKey::Final(b'F'),
        // F1-F4 are the SS3 block; modified they join the CSI form below.
        Key::F1 => SpecialKey::Final(b'P'),
        Key::F2 => SpecialKey::Final(b'Q'),
        Key::F3 => SpecialKey::Final(b'R'),
        Key::F4 => SpecialKey::Final(b'S'),
        Key::Insert => SpecialKey::Tilde(2),
        Key::Delete => SpecialKey::Tilde(3),
        Key::PageUp => SpecialKey::Tilde(5),
        Key::PageDown => SpecialKey::Tilde(6),
        // 16 and 22 are unassigned; the gaps are part of the standard.
        Key::F5 => SpecialKey::Tilde(15),
        Key::F6 => SpecialKey::Tilde(17),
        Key::F7 => SpecialKey::Tilde(18),
        Key::F8 => SpecialKey::Tilde(19),
        Key::F9 => SpecialKey::Tilde(20),
        Key::F10 => SpecialKey::Tilde(21),
        Key::F11 => SpecialKey::Tilde(23),
        Key::F12 => SpecialKey::Tilde(24),
        _ => return None,
    })
}

pub fn key_to_bytes(key: eframe::egui::Key, modifiers: eframe::egui::Modifiers) -> Option<Vec<u8>> {
    use eframe::egui::Key;

    if modifiers.ctrl && !modifiers.alt {
        let name = key.name();
        if name.len() == 1 {
            let byte = name.as_bytes()[0];
            if byte.is_ascii_alphabetic() {
                return Some(vec![byte.to_ascii_lowercase() & 0x1f]);
            }
        }
    }

    // Alt+letter sends ESC-prefixed lowercase (readline word motions etc.).
    if modifiers.alt && !modifiers.ctrl {
        let name = key.name();
        if name.len() == 1 {
            let byte = name.as_bytes()[0];
            if byte.is_ascii_alphabetic() {
                return Some(vec![0x1b, byte.to_ascii_lowercase()]);
            }
        }
    }

    // Shift+Tab is CBT, which the screen model already implements. Without
    // this it sent a plain tab, so shift-tab completion had no way to work.
    if key == Key::Tab && modifiers.shift && !modifiers.ctrl && !modifiers.alt {
        return Some(b"\x1b[Z".to_vec());
    }

    // Arrows, Home/End, the tilde block and the function keys all take a
    // modifier parameter. Sending the unmodified sequence for a modified press
    // is what made Ctrl+Arrow, Shift+Arrow and Alt+Arrow indistinguishable
    // from a bare arrow, which is most of what tmux and vim bind.
    if let Some(special) = special_key(key) {
        let modifier = xterm_modifier(modifiers);
        return Some(match (special, modifier) {
            // F1-F4 unmodified keep their SS3 spelling; the cursor and
            // Home/End keys use CSI.
            (SpecialKey::Final(final_byte @ b'P'..=b'S'), 1) => vec![0x1b, b'O', final_byte],
            (SpecialKey::Final(final_byte), 1) => vec![0x1b, b'[', final_byte],
            (SpecialKey::Tilde(number), 1) => format!("\x1b[{number}~").into_bytes(),
            (SpecialKey::Final(final_byte), modifier) => {
                format!("\x1b[1;{modifier}{}", final_byte as char).into_bytes()
            }
            (SpecialKey::Tilde(number), modifier) => {
                format!("\x1b[{number};{modifier}~").into_bytes()
            }
        });
    }

    let bytes: &[u8] = match key {
        Key::Enter => b"\r",
        Key::Tab => b"\t",
        Key::Backspace => &[0x7f],
        Key::Escape => &[0x1b],
        _ => return None,
    };
    Some(bytes.to_vec())
}
