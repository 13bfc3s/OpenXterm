//! Keeping the terminal the largest thing on screen when the window is small.
//!
//! Measured at the minimum window size (900x560 pixels) and 150% scale, which
//! leaves 600x373 points: the sidebar kept its saved 293 points, half the
//! window, and each pane of a split was barely 20 columns wide.

use crate::ui_prefs::{MAX_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH};

/// The share of the window the sidebar may take at most.
pub const SIDEBAR_SHARE: f32 = 0.35;

/// The widths the sidebar may have in a window `window_width` points wide:
/// its usual range, with the top capped at [`SIDEBAR_SHARE`] of the window
/// but never below the usual minimum, so it stays usable.
pub fn sidebar_width_range(window_width: f32) -> (f32, f32) {
    let cap = (window_width * SIDEBAR_SHARE).clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
    (MIN_SIDEBAR_WIDTH, cap)
}

/// The width the sidebar opens at: the user's saved width, within the range
/// for this window. The saved width itself is untouched, so the sidebar
/// returns to it when the window is large again.
pub fn sidebar_width(saved: f32, window_width: f32) -> f32 {
    let (min, max) = sidebar_width_range(window_width);
    saved.clamp(min, max)
}
