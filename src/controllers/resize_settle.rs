//! When a terminal pane's new size is applied to its screen and its PTY.
//!
//! A pane asks for its size every frame. Applying a new *width* is expensive:
//! the screen re-wraps every line of history (`TermScreen::reflow`), and the
//! shell receives a `SIGWINCH` and redraws its prompt. During a divider drag
//! or a window resize the width changes on nearly every frame, so applying
//! each one re-wrapped a long history dozens of times a second and left a
//! redrawn prompt in history for every frame of the drag.
//!
//! So a width change waits until the width has stopped moving for
//! [`WIDTH_SETTLE`]. Everything cheap is still immediate: the first size a pane
//! gives, and a change of height alone, which re-wraps nothing.

use std::time::{Duration, Instant};

/// How long the width must stay unchanged before it is applied.
///
/// Long enough to cover the gap between frames of a drag, short enough that
/// letting go of a divider feels instant.
pub const WIDTH_SETTLE: Duration = Duration::from_millis(80);

/// Size as (columns, rows).
pub type GridSize = (usize, usize);

/// Per-pane resize state. Feed it the size the pane wants with
/// [`ResizeSettle::request`] every frame, and ask [`ResizeSettle::due`] for a
/// width that has finished settling.
#[derive(Clone, Debug, Default)]
pub struct ResizeSettle {
    /// The size last handed out to be applied.
    applied: Option<GridSize>,
    /// A width waiting to settle, and when it was first asked for.
    pending_cols: Option<(usize, Instant)>,
    /// The latest height asked for, applied with the pending width.
    wanted_rows: usize,
}

impl ResizeSettle {
    /// Record the size the pane wants at `now`. Returns a size to apply right
    /// away, if anything should change now.
    pub fn request(&mut self, wanted: GridSize, now: Instant) -> Option<GridSize> {
        let (cols, rows) = wanted;
        self.wanted_rows = rows;
        let Some((applied_cols, applied_rows)) = self.applied else {
            self.applied = Some(wanted);
            return Some(wanted);
        };

        if cols == applied_cols {
            self.pending_cols = None;
        } else if self.pending_cols.map(|(pending, _)| pending) != Some(cols) {
            self.pending_cols = Some((cols, now));
        }

        if rows != applied_rows {
            let size = (applied_cols, rows);
            self.applied = Some(size);
            return Some(size);
        }
        None
    }

    /// The settled size to apply at `now`, once a pending width has gone
    /// [`WIDTH_SETTLE`] without changing. Returns it once.
    pub fn due(&mut self, now: Instant) -> Option<GridSize> {
        let (cols, since) = self.pending_cols?;
        if now.duration_since(since) < WIDTH_SETTLE {
            return None;
        }
        self.pending_cols = None;
        let size = (cols, self.wanted_rows);
        self.applied = Some(size);
        Some(size)
    }

    /// When a pending width will be due, so the caller can schedule a frame
    /// for it instead of polling.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending_cols.map(|(_, since)| since + WIDTH_SETTLE)
    }
}
