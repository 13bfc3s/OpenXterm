//! Reduced motion: whether the window animates, and what replaces a flash.
//!
//! Some people get headaches or nausea from motion on screen, and desktops
//! offer a setting for it; GNOME's is `enable-animations`. With motion
//! reduced, the bell is a still border held for a moment instead of a fading
//! border or wash, blinking text stays lit, and egui's own animations (opening a
//! group, the scrollbar growing) jump to their end.

use crate::ui_prefs::{ReduceMotion, TerminalBell};

/// How long the whole-terminal bell's fading wash lasts, in seconds.
pub const BELL_FLASH_SECONDS: f64 = 0.18;

/// How long the bell's border shows, in seconds, fading or still: longer than
/// the wash, since it is a much smaller thing to notice.
pub const BELL_BORDER_SECONDS: f64 = 0.4;

/// What the desktop's `gsettings get org.gnome.desktop.interface
/// enable-animations` printed, as whether it asks for reduced motion. `None`
/// for anything else (no GNOME schema, an error): the caller falls back.
pub fn desktop_reduces_motion(gsettings_output: &str) -> Option<bool> {
    match gsettings_output.trim() {
        "false" => Some(true),
        "true" => Some(false),
        _ => None,
    }
}

/// Whether to reduce motion, given the preference and what the desktop said
/// (`None` when it could not be read: then motion stays on).
pub fn reduces_motion(preference: ReduceMotion, desktop: Option<bool>) -> bool {
    match preference {
        ReduceMotion::On => true,
        ReduceMotion::Off => false,
        ReduceMotion::System => desktop.unwrap_or(false),
    }
}

/// What the visual bell shows `elapsed` seconds after it rang.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BellCue {
    None,
    /// A wash over the pane at this opacity (0.0 to 1.0), fading out.
    Wash(f32),
    /// A border round the pane at this opacity (0.0 to 1.0): fading out, or
    /// held at 1.0 with motion reduced.
    Border(f32),
}

pub fn bell_cue(mode: TerminalBell, elapsed: f64, reduce_motion: bool) -> BellCue {
    let as_border = match mode {
        TerminalBell::Off => return BellCue::None,
        TerminalBell::Border => true,
        TerminalBell::Visual => reduce_motion,
    };
    let lasts = if as_border {
        BELL_BORDER_SECONDS
    } else {
        BELL_FLASH_SECONDS
    };
    if !(0.0..lasts).contains(&elapsed) {
        return BellCue::None;
    }
    let left = ((lasts - elapsed) / lasts) as f32;
    match (as_border, reduce_motion) {
        (true, true) => BellCue::Border(1.0),
        (true, false) => BellCue::Border(left),
        (false, _) => BellCue::Wash(left),
    }
}

/// Whether SGR-blinking text is drawn in its off phase now: never with
/// motion reduced, where it stays lit.
pub fn blink_hidden(phase: f64, reduce_motion: bool) -> bool {
    !reduce_motion && phase >= 0.5
}
