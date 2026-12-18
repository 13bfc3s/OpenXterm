//! How a mouse press and a drag past the pane's edge act on a terminal
//! selection.
//!
//! Selecting more than a screenful used to be impossible: a drag only moved
//! the selection while the pointer was over a visible row, and Shift+press
//! always started a new selection. Now a drag beyond the top or bottom edge
//! scrolls the pane and keeps extending, faster the further out the pointer
//! is, and Shift+click extends an existing selection to the click, so a long
//! swath can be taken by clicking its start, scrolling, and Shift+clicking
//! its end, as in xterm and GNOME Terminal.

/// What a primary-button press over the pane does to the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressAction {
    /// Start a new selection at the pressed cell.
    Start,
    /// Keep the selection's anchor and move its other end to the pressed
    /// cell (and on with the drag that follows).
    Extend,
}

/// Shift+press extends a selection that already exists in this pane;
/// anything else starts a new one.
pub fn press_action(shift: bool, selection_in_pane: bool) -> PressAction {
    if shift && selection_in_pane {
        PressAction::Extend
    } else {
        PressAction::Start
    }
}

/// Lines a second just past the edge; each further line height out adds
/// as much again, up to [`MAX_AUTOSCROLL_SPEED`].
pub const AUTOSCROLL_SPEED: f32 = 12.0;
/// The fastest edge-scrolling goes, in lines a second.
pub const MAX_AUTOSCROLL_SPEED: f32 = 240.0;

/// How fast to scroll, in lines a second, while a selection is dragged with
/// the pointer at `pointer_y`, given the text area's `top` and `bottom`:
/// negative is up into the scrollback, positive down, zero inside. By time
/// rather than per frame, so the speed does not depend on the frame rate
/// (one line a frame was over a hundred a second, too fast to stop on).
pub fn autoscroll_speed(pointer_y: f32, top: f32, bottom: f32, line_height: f32) -> f32 {
    let line_height = line_height.max(1.0);
    let speed = |distance: f32| {
        (AUTOSCROLL_SPEED * (1.0 + distance / line_height)).min(MAX_AUTOSCROLL_SPEED)
    };
    if pointer_y < top {
        -speed(top - pointer_y)
    } else if pointer_y > bottom {
        speed(pointer_y - bottom)
    } else {
        0.0
    }
}

/// Whole lines to scroll this frame at `speed` over `dt` seconds, with the
/// fraction left over from earlier frames in `carry`; returns the lines and
/// the new carry. The carry is dropped when the speed changes direction or
/// stops, so a pointer that comes back inside does not move one more line.
pub fn autoscroll_step(speed: f32, dt: f32, carry: f32) -> (i32, f32) {
    if speed == 0.0 || (carry != 0.0 && carry.signum() != speed.signum()) {
        return (0, 0.0);
    }
    let total = carry + speed * dt.clamp(0.0, 0.1);
    let lines = total.trunc();
    (lines as i32, total - lines)
}

/// The scroll offset after `lines` of edge-scrolling from `offset`, kept
/// within `0..=max_offset`.
pub fn autoscroll_offset(offset: f32, lines: i32, line_height: f32, max_offset: f32) -> f32 {
    (offset + lines as f32 * line_height.max(1.0)).clamp(0.0, max_offset.max(0.0))
}

/// A selection's endpoints after `evicted_now - evicted_then` scrollback lines
/// dropped off the top, so the highlight stays on its text. `None` when
/// either end scrolled away with them.
pub fn shift_for_eviction(
    anchor: (usize, usize),
    head: (usize, usize),
    evicted_then: u64,
    evicted_now: u64,
) -> Option<((usize, usize), (usize, usize))> {
    let delta = evicted_now.saturating_sub(evicted_then) as usize;
    let shift = |(line, col): (usize, usize)| line.checked_sub(delta).map(|line| (line, col));
    Some((shift(anchor)?, shift(head)?))
}
