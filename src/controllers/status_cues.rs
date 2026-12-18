//! What a status indicator shows besides its color.
//!
//! A green, amber or red dot says nothing to someone who cannot tell those
//! colors apart, which is about one man in twelve. Every state here has its
//! own shape too, and a word: the shape for the eye, the word for a screen
//! reader and the tooltip. Color stays, as the quickest of the three cues for
//! everyone who can use it.

use egui_phosphor::regular as ph;

/// A state's shape and word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub glyph: &'static str,
    pub text: &'static str,
}

/// A terminal tab's status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabStatus {
    Running,
    /// Output arrived in a background tab.
    Activity,
    Exited,
}

pub const fn tab_cue(status: TabStatus) -> Cue {
    match status {
        TabStatus::Running => Cue {
            glyph: "\u{25cf}",
            text: "running",
        },
        TabStatus::Activity => Cue {
            glyph: ph::DOTS_THREE_CIRCLE,
            text: "new output",
        },
        TabStatus::Exited => Cue {
            glyph: ph::X_CIRCLE,
            text: "process exited",
        },
    }
}

/// A saved tunnel's status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunnelStatus {
    Up,
    Connecting,
    Down,
    Stopped,
}

pub const fn tunnel_cue(status: TunnelStatus) -> Cue {
    match status {
        TunnelStatus::Up => Cue {
            glyph: ph::CHECK_CIRCLE,
            text: "up",
        },
        TunnelStatus::Connecting => Cue {
            glyph: ph::DOTS_THREE_CIRCLE,
            text: "connecting",
        },
        TunnelStatus::Down => Cue {
            glyph: ph::WARNING_CIRCLE,
            text: "down",
        },
        TunnelStatus::Stopped => Cue {
            glyph: ph::STOP_CIRCLE,
            text: "stopped",
        },
    }
}
