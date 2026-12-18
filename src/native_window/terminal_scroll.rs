//! Terminal scrollbar geometry and scroll offsets.

/// Width in points of the gutter reserved at a terminal pane's right edge for
/// its scrollbar. The text grid stops short of it, so a press in the gutter can
/// never begin a text selection - egui's floating scrollbar allocates no width
/// of its own, which is why dragging the bar used to select text instead.
pub const TERMINAL_SCROLLBAR_GUTTER: f32 = 12.0;

/// Height in points of each of the scrollbar's arrow buttons. The space is
/// always reserved by the layout so the handle does not jump when the arrows
/// fade in on hover.
pub const TERMINAL_SCROLLBAR_ARROW: f32 = 11.0;

/// Shortest the drag handle is allowed to get, so a huge scrollback still
/// leaves something grabbable.
pub const TERMINAL_SCROLLBAR_MIN_HANDLE: f32 = 18.0;

/// Column count for a terminal pane `available_x` points wide, reserving
/// `gutter` points for the scrollbar. Clamped to the range the PTY resize path
/// accepts.
pub fn terminal_grid_cols(available_x: f32, char_width: f32, gutter: f32) -> usize {
    let usable = (available_x - gutter).max(0.0);
    ((usable / char_width.max(1.0)) as usize).clamp(20, 400)
}

/// Largest scroll offset for `content_height` inside `viewport_height`.
pub fn max_scroll_offset(content_height: f32, viewport_height: f32) -> f32 {
    (content_height - viewport_height).max(0.0)
}

/// Whether the viewport sits at the bottom of the content, within `epsilon`.
/// The pane tracks this itself rather than relying on `stick_to_bottom(true)`:
/// egui recomputes its private `scroll_stuck_to_end` from the offset every
/// frame and re-pins before honoring a programmatic offset, so an unconditional
/// stick would snap the handle back to the bottom mid-drag.
pub fn scroll_pinned_to_bottom(
    offset: f32,
    content_height: f32,
    viewport_height: f32,
    epsilon: f32,
) -> bool {
    offset >= max_scroll_offset(content_height, viewport_height) - epsilon
}

/// Offset after clicking an arrow button: one `step` toward the top or bottom.
pub fn scroll_offset_after_arrow(offset: f32, step: f32, up: bool, max_offset: f32) -> f32 {
    let target = if up { offset - step } else { offset + step };
    target.clamp(0.0, max_offset.max(0.0))
}

/// Offset after `delta` points of wheel travel (positive is up), moving whole
/// lines only, and the travel left over for the next frame. Nothing is carried
/// past either end, so reversing at the top or bottom responds at once.
pub fn scroll_offset_after_wheel(
    offset: f32,
    delta: f32,
    line_height: f32,
    max_offset: f32,
) -> (f32, f32) {
    let lines = (delta / line_height).trunc();
    let rest = delta - lines * line_height;
    let max_offset = max_offset.max(0.0);
    let target = offset - lines * line_height;
    if target <= 0.0 || target >= max_offset {
        (target.clamp(0.0, max_offset), 0.0)
    } else {
        (target, rest)
    }
}

/// Geometry of a terminal pane's overlay scrollbar, in screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerminalScrollbarLayout {
    /// The scroll-up arrow button at the top of the gutter.
    pub up: eframe::egui::Rect,
    /// The scroll-down arrow button at the bottom of the gutter.
    pub down: eframe::egui::Rect,
    /// The full travel area the handle moves within.
    pub track: eframe::egui::Rect,
    /// The draggable handle at its current position.
    pub handle: eframe::egui::Rect,
}

/// Lay out the overlay scrollbar inside `gutter`, centering a `width`-point bar
/// horizontally. Returns `None` when the content fits the viewport (nothing to
/// scroll) or the gutter is too short to hold arrows plus a usable handle, in
/// which case no scrollbar should be drawn or sensed at all.
pub fn terminal_scrollbar_layout(
    gutter: eframe::egui::Rect,
    width: f32,
    offset: f32,
    content_height: f32,
    viewport_height: f32,
    arrow: f32,
    min_handle: f32,
) -> Option<TerminalScrollbarLayout> {
    let max_offset = max_scroll_offset(content_height, viewport_height);
    if max_offset <= 0.0 || viewport_height <= 0.0 {
        return None;
    }
    let track_top = gutter.top() + arrow;
    let track_height = gutter.height() - 2.0 * arrow;
    if track_height < min_handle {
        return None;
    }

    let center_x = gutter.center().x;
    let half = (width.max(1.0)) / 2.0;
    let (left, right) = (center_x - half, center_x + half);

    let handle_height = (viewport_height / content_height * track_height)
        .clamp(min_handle.min(track_height), track_height);
    let travel = (track_height - handle_height).max(0.0);
    let handle_top = track_top + (offset.clamp(0.0, max_offset) / max_offset) * travel;

    Some(TerminalScrollbarLayout {
        up: eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(left, gutter.top()),
            eframe::egui::pos2(right, gutter.top() + arrow),
        ),
        down: eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(left, gutter.bottom() - arrow),
            eframe::egui::pos2(right, gutter.bottom()),
        ),
        track: eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(left, track_top),
            eframe::egui::pos2(right, track_top + track_height),
        ),
        handle: eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(left, handle_top),
            eframe::egui::pos2(right, handle_top + handle_height),
        ),
    })
}

/// Scroll offset while dragging the handle. `grab` is how far below the
/// handle's top edge the drag started, so the handle tracks the pointer
/// instead of jumping to center on grab.
pub fn scroll_offset_from_handle_drag(
    pointer_y: f32,
    grab: f32,
    track_top: f32,
    track_height: f32,
    handle_height: f32,
    content_height: f32,
    viewport_height: f32,
) -> f32 {
    let max_offset = max_scroll_offset(content_height, viewport_height);
    let travel = (track_height - handle_height).max(0.0);
    if travel <= 0.0 || max_offset <= 0.0 {
        return 0.0;
    }
    let handle_top = pointer_y - grab - track_top;
    ((handle_top / travel) * max_offset).clamp(0.0, max_offset)
}

/// Overlay scrollbar presentation for a hover animation `t` in `0..=1`:
/// (bar width in points, alpha multiplier, whether the arrows are shown).
/// At rest the bar is fully transparent, matching the auto-hide behavior of
/// egui's floating scrollbar.
pub fn scrollbar_reveal(t: f32) -> (f32, f32, bool) {
    let t = t.clamp(0.0, 1.0);
    let width = 3.0 + 5.0 * t;
    (width, t, t > 0.5)
}
