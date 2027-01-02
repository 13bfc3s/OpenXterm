//! Terminal input, selection and paste plumbing.

use super::*;

pub fn terminal_selection_sense() -> eframe::egui::Sense {
    eframe::egui::Sense::click_and_drag()
}

pub fn copy_terminal_selection_on_release(
    copy_on_select: bool,
    released: bool,
    start: (usize, usize),
    end: (usize, usize),
    selected_text: impl FnOnce() -> String,
) -> Option<String> {
    if !copy_on_select || !released || start == end {
        return None;
    }

    let text = selected_text();
    (!text.is_empty()).then_some(text)
}

/// Make `text` the primary selection, best effort: a desktop without one
/// simply keeps the old selection.
#[cfg(target_os = "linux")]
pub(super) fn set_primary_selection(text: &str) {
    use arboard::{LinuxClipboardKind, SetExtLinux};

    if text.is_empty() {
        return;
    }
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        let _ = clipboard
            .set()
            .clipboard(LinuxClipboardKind::Primary)
            .text(text.to_string());
    }
}

/// Windows and macOS have no primary selection.
#[cfg(not(target_os = "linux"))]
pub(super) fn set_primary_selection(_text: &str) {}

#[cfg(not(target_os = "linux"))]
pub(super) fn primary_selection_text() -> Option<String> {
    None
}

/// The primary selection's text, if there is any.
#[cfg(target_os = "linux")]
pub(super) fn primary_selection_text() -> Option<String> {
    use arboard::{GetExtLinux, LinuxClipboardKind};

    arboard::Clipboard::new()
        .and_then(|mut clipboard| {
            clipboard
                .get()
                .clipboard(LinuxClipboardKind::Primary)
                .text()
        })
        .ok()
        .filter(|text| !text.is_empty())
}

/// Where a mouse paste takes its text from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MousePasteSource {
    /// The clipboard (Ctrl+C / Ctrl+Shift+C).
    Clipboard,
    /// The X11 primary selection: whatever text was last selected, in any
    /// program, with no copy needed.
    Selection,
}

/// What a click on a terminal pane pastes, if anything.
///
/// Middle-click pastes the primary selection, as it does everywhere on the
/// Linux desktop: select in a browser, middle-click in the terminal. It did
/// nothing at all with the default right-click setting, and pasted the
/// clipboard rather than the selection with the middle-click one. Right-click
/// still pastes the clipboard, and Shift+right-click is the pane menu. Nothing
/// is pasted while a program owns the mouse (it gets the click) or with mouse
/// paste turned off.
pub fn mouse_paste_source(
    mode: crate::ui_prefs::MousePaste,
    button: eframe::egui::PointerButton,
    shift: bool,
    app_owns_mouse: bool,
) -> Option<MousePasteSource> {
    use crate::ui_prefs::MousePaste;
    use eframe::egui::PointerButton;

    if app_owns_mouse {
        return None;
    }
    match (mode, button) {
        (MousePaste::Off, _) => None,
        (MousePaste::Right, PointerButton::Secondary) if !shift => {
            Some(MousePasteSource::Clipboard)
        }
        (MousePaste::Right | MousePaste::Middle, PointerButton::Middle) => {
            Some(MousePasteSource::Selection)
        }
        _ => None,
    }
}

/// A text selection in a terminal pane; positions are (line, column)
/// into the pane's full line list (scrollback plus live screen).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct TermSelection {
    pub(super) tab: usize,
    pub(super) pane: usize,
    pub(super) anchor: (usize, usize),
    pub(super) head: (usize, usize),
    pub(super) dragging: bool,
    /// The pane's scrollback eviction count when the endpoints were
    /// captured; used to shift the line indexes as old lines drop out.
    pub(super) evicted: u64,
}

impl TermSelection {
    pub(super) fn ordered(&self) -> ((usize, usize), (usize, usize)) {
        if self.head < self.anchor {
            (self.head, self.anchor)
        } else {
            (self.anchor, self.head)
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
}

/// The inclusive column span of the "word" at `col` in a row of cells,
/// where a word is a run of alphanumerics plus common path/identifier
/// punctuation. Returns `None` on whitespace or out-of-range columns.
pub fn word_span(row: &[crate::term_screen::Cell], col: usize) -> Option<(usize, usize)> {
    let is_word = |index: usize| {
        row.get(index).is_some_and(|cell| {
            let ch = cell.character;
            !cell.is_wide_continuation()
                && (ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '~' | ':' | '@'))
        })
    };
    if !is_word(col) {
        return None;
    }
    let mut from = col;
    while from > 0 && is_word(from - 1) {
        from -= 1;
    }
    let mut to = col;
    while is_word(to + 1) {
        to += 1;
    }
    Some((from, to))
}

/// Translate egui input events into terminal writes (text, paste with
/// bracketed-paste handling, and key sequences honoring DECCKM).
pub(super) fn forward_events(terminal: &mut EmbeddedTerminal, events: &[eframe::egui::Event]) {
    use eframe::egui::Event;
    for event in events {
        match event {
            Event::Text(text) => terminal.write_input(text.as_bytes()),
            Event::Paste(text) => terminal.write_paste(text),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                if let Some(bytes) = key_to_bytes(*key, *modifiers) {
                    terminal.write_key(&bytes);
                }
            }
            _ => {}
        }
    }
}

/// What this frame's keys pick from a finished pane's end-of-session menu.
pub(super) fn session_end_action(
    events: &[eframe::egui::Event],
) -> Option<crate::controllers::session_end::EndAction> {
    use crate::controllers::session_end::{end_action, EndKey};
    use eframe::egui::{Event, Key};

    end_action(events.iter().map(|event| match event {
        Event::Key {
            key: Key::Enter,
            pressed: true,
            ..
        } => EndKey::Enter,
        Event::Text(text) => EndKey::Text(text),
        _ => EndKey::Other,
    }))
}

/// The blurb a workspace section opens with. Keyed by section name rather than
/// read off the model's `active_section`, so a section rendered in a pop-over
/// shows *its own* description - previously the toolbar Settings button opened
/// Settings without changing `active_section`, and the pop-over displayed
/// whichever blurb happened to be selected.
pub fn section_detail_text(section: &str, session_count: usize) -> String {
    match section {
        "Local Terminal" => format!(
            "Local terminal workspace\n\n{}\n\nUse the toolbar's Local terminal action to open a shell while the workstation window remains open.",
            WorkstationLayout::default_local_terminal().summary()
        ),
        "SSH Sessions" => format!(
            "Saved SSH sessions ({session_count})\n\nCreate, launch, and delete saved SSH profiles. Sessions persist to the OpenXterm config directory, support identity files or password credential references, and connect through embedded terminal tabs."
        ),
        "SFTP Browser" => "SFTP Browser\n\nBrowse a saved session's files over SFTP, or over FTPS or FTP where the session is set to, or launch an interactive SFTP terminal tab when you need the raw client.".to_string(),
        "Secure Credentials" => concat!(
            "Secure Credentials\n\n",
            "Store, update, and delete password/passphrase secrets in the desktop keyring ",
            "through opaque credential references; session profiles keep only keyring:// ",
            "references, never plaintext secrets."
        )
        .to_string(),
        "Port Forwarding" => "Port Forwarding\n\nManage local, remote, and dynamic SSH tunnel plans attached to saved sessions, and watch live status for the forwards of connected sessions.".to_string(),
        "Network Tools" => concat!(
            "Network Tools\n\n",
            "Run bounded, transparent diagnostics such as ping, DNS lookup, traceroute, whois, ",
            "and single TCP port checks. Plans use structured argv and reject unsafe targets or port ranges."
        )
        .to_string(),
        "Settings" => "Settings\n\nGlobal terminal appearance, UI scale, resize locks, and behavior preferences plus command snippets, persisted to prefs.json in the config directory.".to_string(),
        "X11 / Remote GUI" => "X11 / Remote GUI\n\nDiagnose the display environment (DISPLAY classification, session type, and xauth forwarding-cookie checks) for remote graphical workflows, and launch installed VNC/RDP clients against validated targets.".to_string(),
        _ => "Unknown workspace section".to_string(),
    }
}

/// Default pop-over size for a section. The three content-heavy sections get a
/// wider, taller window; the diagnostic ones fit in a narrower panel.
pub fn section_window_size(section: &str) -> (f32, f32) {
    match section {
        "SSH Sessions" | "SFTP Browser" => (840.0, 620.0),
        // Room for the pages list, and beside it a setting's words and the
        // longest choice on one line.
        "Settings" => (860.0, 640.0),
        // A tunnel card puts its controls and a forward with its status on
        // one line each.
        "Port Forwarding" => (760.0, 540.0),
        _ => (560.0, 480.0),
    }
}

/// Rewrite a frame's events into what a terminal expects, so the clipboard
/// chords the window manager claims still reach the shell.
///
/// `egui-winit` intercepts the platform copy/cut chords in `on_keyboard_input`,
/// pushes `Event::Copy`/`Event::Cut`, and returns *before* emitting the matching
/// `Event::Key`. A terminal therefore never saw Ctrl+C at all: it neither
/// copied (there was no keyboard copy path) nor interrupted, so a runaway
/// command could not be stopped from the keyboard.
///
/// In a terminal, Ctrl+C means "send `^C` (0x03) to the foreground process" -
/// that is how you interrupt a running command - and Ctrl+X means `0x18`. The
/// shifted chords stay clipboard actions, matching GNOME Terminal and Konsole:
/// Ctrl+Shift+C copies. Because `Event::Copy` carries no modifiers, the frame's
/// modifier state is passed in.
///
/// Which chord is the clipboard action and which is the control byte is the
/// user's choice ([`crate::ui_prefs::ClipboardChord`]); whichever they pick, the
/// other half of the pair still reaches the terminal, so choosing one never
/// costs the other.
///
/// Only chords with `ctrl` held are rewritten, so macOS's Cmd+C - which arrives
/// with `command` but not `ctrl` - keeps copying.
///
/// The frame's modifier state is where the keys ended up, not where they were
/// when the chord was pressed. A chord pressed and let go within one frame - a
/// quick tap while the app is busy, a remote desktop or `xdotool` delivering
/// it all at once - ends with nothing held, and Ctrl+C was lost. egui-winit
/// swallows only the press: the letter's release still arrives, carrying the
/// modifiers held at that moment, so a release later in the same frame says
/// which chord it was.
pub fn terminal_input_events(
    events: &[eframe::egui::Event],
    modifiers: eframe::egui::Modifiers,
    bindings: crate::ui_prefs::ClipboardBindings,
) -> Vec<eframe::egui::Event> {
    use eframe::egui::{Event, Key, Modifiers};

    // The synthetic press stands in for the key egui-winit consumed. Ctrl+C,
    // Ctrl+X and Ctrl+V become 0x03, 0x18 and 0x16 through `key_to_bytes`.
    let as_ctrl_key = |key: Key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::default()
        },
    };
    // The modifiers held when `letter` was pressed: those on its release
    // later in this frame, or the frame's own state if it is still held.
    let chord_at = |index: usize, letter: Key| {
        events[index + 1..]
            .iter()
            .find_map(|later| match later {
                Event::Key {
                    key,
                    pressed: false,
                    modifiers,
                    ..
                } if *key == letter => Some(*modifiers),
                _ => None,
            })
            .unwrap_or(modifiers)
    };
    // A chord that is not the configured clipboard action is passed through
    // to the shell as its control byte instead.
    let control_byte = |index: usize, letter: Key, chord: crate::ui_prefs::ClipboardChord| {
        let held = chord_at(index, letter);
        held.ctrl && !chord.is_clipboard(held.shift)
    };

    events
        .iter()
        .enumerate()
        .map(|(index, event)| match event {
            Event::Copy if control_byte(index, Key::C, bindings.copy) => as_ctrl_key(Key::C),
            Event::Cut if control_byte(index, Key::X, bindings.copy) => as_ctrl_key(Key::X),
            // An image cannot be typed into a shell, but the program in it may
            // take one from the clipboard itself when it sees ^V.
            Event::Paste(_) | Event::PasteImage(_)
                if control_byte(index, Key::V, bindings.paste) =>
            {
                as_ctrl_key(Key::V)
            }
            // The clipboard half stays as-is: `Event::Paste` is applied by
            // `forward_events`, and `Event::Copy` by the pane renderer once it
            // confirms it owns a selection.
            other => other.clone(),
        })
        .collect()
}

/// Give back the clipboard events of the chords egui-winit no longer claims:
/// since 0.37 it turns only the bare Ctrl+C, X and V into them, and passes the
/// chord on as a key when Shift or Alt is held too. Ctrl+Shift+C and
/// Ctrl+Shift+V are the clipboard chords of a terminal
/// ([`terminal_input_events`]), and they work in a text field as well.
///
/// `clipboard` is read for each paste. With nothing to paste the press is
/// dropped, as egui-winit drops its own.
pub fn claim_clipboard_chords(
    events: &mut Vec<eframe::egui::Event>,
    mut clipboard: impl FnMut() -> Option<String>,
) {
    use eframe::egui::{Event, Key};

    events.retain_mut(|event| {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return true;
        };
        if !modifiers.command {
            return true;
        }
        *event = match key {
            Key::C => Event::Copy,
            Key::X => Event::Cut,
            Key::V => match clipboard() {
                Some(text) => Event::Paste(text.replace("\r\n", "\n")),
                None => return false,
            },
            _ => return true,
        };
        true
    });
}

/// Runs [`claim_clipboard_chords`] on the input of every window, Settings and
/// the other tool windows included.
pub(super) struct ClipboardChords;

impl eframe::egui::Plugin for ClipboardChords {
    fn debug_name(&self) -> &'static str {
        "openxterm-clipboard-chords"
    }

    fn input_hook(&mut self, _ctx: &eframe::egui::Context, input: &mut eframe::egui::RawInput) {
        claim_clipboard_chords(&mut input.events, NativeWorkstationApp::clipboard_text);
    }
}

/// Drop Escape from a terminal's input when it is dismissing something else:
/// closing an open menu, or leaving a text field (the quick-connect box) that
/// handed focus back to the terminal this frame. Sent on as well, the shell
/// read it as the start of a Meta chord and swallowed the next key, so the
/// first letter typed afterwards (`echo` arriving as `cho`) vanished, and a
/// paste right after showed its bracketed-paste markers as text.
pub fn without_dismissing_escape(
    mut events: Vec<eframe::egui::Event>,
    dismissing: bool,
) -> Vec<eframe::egui::Event> {
    if dismissing {
        events.retain(|event| {
            !matches!(
                event,
                eframe::egui::Event::Key {
                    key: eframe::egui::Key::Escape,
                    ..
                }
            )
        });
    }
    events
}

/// Turn each Alt chord into the single input a terminal expects: `ESC` and the
/// character, as xterm sends with its default `metaSendsEscape`.
///
/// egui reports Alt+b as a key press followed by the text `b`. The press
/// became `ESC b` and the text was typed as well, so Alt+b in bash moved back
/// a word *and* inserted a `b`; Alt+. (the last argument) only typed a dot,
/// since a key press for punctuation has no byte form. Folding the pair into
/// one `ESC`-prefixed text covers letters, digits and punctuation alike, and
/// keeps Shift (Alt+Shift+b sends `ESC B`). An Alt press with no text, such
/// as Alt+Left, is left for the key translation. AltGr is not Alt here (xkb
/// reports it as level 3), so characters typed with it are unaffected.
pub fn fold_alt_chords(events: Vec<eframe::egui::Event>) -> Vec<eframe::egui::Event> {
    use eframe::egui::Event;

    let mut folded = Vec::with_capacity(events.len());
    let mut events = events.into_iter().peekable();
    while let Some(event) = events.next() {
        if let Event::Key {
            pressed: true,
            modifiers,
            ..
        } = &event
        {
            if modifiers.alt && !modifiers.ctrl && !modifiers.command {
                if let Some(Event::Text(text)) = events.peek() {
                    let text = format!("\u{1b}{text}");
                    events.next();
                    folded.push(Event::Text(text));
                    continue;
                }
            }
        }
        folded.push(event);
    }
    folded
}

/// Whether this frame's input should snap the pane's viewport back to the live
/// ("active") line. Typing, pasting, and cursor-key navigation all mean the user
/// is working at the prompt, so the view follows them back down.
///
/// Copying and paging deliberately do not: those are how scrollback is read, and
/// yanking the view to the bottom mid-read would lose the reader's place. Note
/// that egui-winit turns the platform copy chord into `Event::Copy` and never
/// emits a matching `Event::Key`, so matching the event variant is enough.
pub fn events_request_scroll_to_bottom(events: &[eframe::egui::Event]) -> bool {
    use eframe::egui::{Event, Key};

    events.iter().any(|event| match event {
        Event::Text(text) => !text.is_empty(),
        Event::Paste(text) => !text.is_empty(),
        // Clipboard chords are reading gestures, not editing ones.
        Event::Copy | Event::Cut => false,
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => {
            // Paging is for reading scrollback; never chase the prompt.
            if matches!(key, Key::PageUp | Key::PageDown) {
                return false;
            }
            // Otherwise follow whatever actually reaches the shell, which
            // keeps this in step with the keys `forward_events` writes -
            // arrows, Home/End, Enter, and control chords included.
            crate::embedded_terminal::key_to_bytes(*key, *modifiers).is_some()
        }
        _ => false,
    })
}

/// How long the whole-terminal bell flash lasts, in seconds.
pub const BELL_FLASH_SECONDS: f64 = crate::controllers::motion::BELL_FLASH_SECONDS;

/// Whether an OSC 52 write may reach the desktop clipboard this frame.
/// The terminal event is always drained; authorization requires both an
/// explicit opt-in and the currently visible, focused pane.
pub const fn should_apply_osc52_clipboard(
    policy: crate::ui_prefs::Osc52Policy,
    active_tab: bool,
    active_pane: bool,
) -> bool {
    matches!(policy, crate::ui_prefs::Osc52Policy::ActivePane) && active_tab && active_pane
}

/// Opacity (0.0..=1.0) of the whole-terminal bell's overlay `elapsed` seconds after a
/// bell rang: full at the ring, fading linearly to zero over
/// [`BELL_FLASH_SECONDS`]. Returns 0.0 when the bell is not `Visual` or the flash
/// has finished (or has not started, i.e. `elapsed` is negative).
pub fn bell_flash_alpha(mode: crate::ui_prefs::TerminalBell, elapsed: f64) -> f32 {
    match crate::controllers::motion::bell_cue(mode, elapsed, false) {
        crate::controllers::motion::BellCue::Wash(alpha) => alpha,
        _ => 0.0,
    }
}

/// Ask the desktop whether it wants reduced motion; `None` when it cannot
/// say (not GNOME, no `gsettings`). Run once, at startup.
pub(super) fn read_desktop_reduces_motion() -> Option<bool> {
    let argv = crate::launchers::desktop_animations_argv();
    let output = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    crate::controllers::motion::desktop_reduces_motion(&String::from_utf8_lossy(&output.stdout))
}
