//! The terminal pane's overlay scrollbar: wheel, edge autoscroll, handle and arrows.

use super::*;

/// Draw the overlay scrollbar for one pane and return the scroll offset its
/// controls (or the wheel, or a selection dragged past an edge) ask for.
///
/// egui's own bar is disabled, so this is the pane's only scrollbar; it is
/// registered *after* the pane-wide selection interact so its handle and
/// arrows win the hit test. `view` is `(offset, content_height, inner_rect)`
/// of the scrollback viewport.
pub(super) fn overlay_scrollbar(
    ui: &mut eframe::egui::Ui,
    pane_id: (usize, usize),
    pane_rect: eframe::egui::Rect,
    pointer_pos: Option<eframe::egui::Pos2>,
    line_height: f32,
    edge_scroll_lines: i32,
    view: (f32, f32, eframe::egui::Rect),
) -> Option<f32> {
    let (offset, content_height, inner_rect) = view;
    let mut scroll_request: Option<f32> = None;
    // The wheel, whole lines at a time. A notch is about three lines;
    // what is left of a trackpad's smaller steps carries over to the
    // next frame rather than being lost or scrolling a partial line.
    let wheel = ui.input(|input| {
        if input.modifiers.ctrl {
            0.0
        } else {
            input.raw_scroll_delta.y
        }
    });
    if wheel != 0.0 && pointer_pos.is_some_and(|pos| pane_rect.contains(pos)) {
        let carry_id = ui.id().with(("scroll-carry", pane_id));
        let carry = ui
            .data(|data| data.get_temp::<f32>(carry_id))
            .unwrap_or(0.0);
        let (next, rest) = scroll_offset_after_wheel(
            offset,
            wheel + carry,
            line_height.max(1.0),
            max_scroll_offset(content_height, inner_rect.height()),
        );
        ui.data_mut(|data| data.insert_temp(carry_id, rest));
        if next != offset {
            scroll_request = Some(next);
        }
    }
    // A selection dragged past the top or bottom scrolls the pane,
    // every frame until the pointer comes back or the button is let
    // go; the head follows to the new edge row on the next frame.
    if edge_scroll_lines != 0 {
        let next = crate::controllers::terminal_selection::autoscroll_offset(
            offset,
            edge_scroll_lines,
            line_height,
            max_scroll_offset(content_height, inner_rect.height()),
        );
        if next != offset {
            scroll_request = Some(next);
        }
        ui.ctx().request_repaint();
    }
    // Purely geometric hover: the pane-wide interact owns the pointer,
    // so a Response-based `hovered()` would never fire for the bar.
    let hover_t = ui.ctx().animate_bool_responsive(
        ui.id().with(("scrollbar-hover", pane_id)),
        ui.rect_contains_pointer(pane_rect),
    );
    let (bar_width, alpha, show_arrows) = scrollbar_reveal(hover_t);
    let gutter = eframe::egui::Rect::from_min_max(
        eframe::egui::pos2(
            pane_rect.right() - TERMINAL_SCROLLBAR_GUTTER,
            inner_rect.top(),
        ),
        eframe::egui::pos2(pane_rect.right(), inner_rect.bottom()),
    );
    // The arrows' space is reserved whether or not they are currently
    // revealed, so the handle does not jump as they fade in.
    let layout = terminal_scrollbar_layout(
        gutter,
        bar_width,
        offset,
        content_height,
        inner_rect.height(),
        TERMINAL_SCROLLBAR_ARROW,
        TERMINAL_SCROLLBAR_MIN_HANDLE,
    );
    if let Some(layout) = layout {
        let max_offset = max_scroll_offset(content_height, inner_rect.height());
        let visuals = ui.visuals().clone();
        let tint = |color: eframe::egui::Color32| {
            eframe::egui::Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                (color.a() as f32 * alpha) as u8,
            )
        };

        // Handle: drag to scroll. The grab offset is remembered so the
        // handle tracks the pointer instead of jumping to center.
        let grab_id = ui.id().with(("scroll-grab", pane_id));
        let handle = ui.interact(
            layout.handle,
            ui.id().with(("scroll-handle", pane_id)),
            eframe::egui::Sense::click_and_drag(),
        );
        if handle.drag_started() {
            let grab = ui
                .input(|input| input.pointer.interact_pos())
                .map(|pos| pos.y - layout.handle.top())
                .unwrap_or(layout.handle.height() / 2.0);
            ui.data_mut(|data| data.insert_temp(grab_id, grab));
        }
        if handle.dragged() {
            let grab = ui
                .data(|data| data.get_temp::<f32>(grab_id))
                .unwrap_or(layout.handle.height() / 2.0);
            if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                scroll_request = Some(scroll_offset_from_handle_drag(
                    pos.y,
                    grab,
                    layout.track.top(),
                    layout.track.height(),
                    layout.handle.height(),
                    content_height,
                    inner_rect.height(),
                ));
            }
        }

        // Arrows: one line per click, only while revealed.
        if show_arrows {
            for (rect, up, key) in [
                (layout.up, true, "scroll-up"),
                (layout.down, false, "scroll-down"),
            ] {
                let response = ui.interact(
                    rect,
                    ui.id().with((key, pane_id)),
                    eframe::egui::Sense::click(),
                );
                if response.clicked() {
                    scroll_request = Some(scroll_offset_after_arrow(
                        offset,
                        line_height.max(1.0),
                        up,
                        max_offset,
                    ));
                }
                let color = if response.hovered() {
                    visuals.widgets.hovered.fg_stroke.color
                } else {
                    visuals.widgets.inactive.fg_stroke.color
                };
                // A small triangle, painted directly so the arrows do
                // not depend on an icon font being loaded.
                let center = rect.center();
                let half = (rect.width() / 2.0).min(TERMINAL_SCROLLBAR_ARROW / 2.0);
                let dy = if up { -half } else { half };
                ui.painter().add(eframe::egui::Shape::convex_polygon(
                    vec![
                        eframe::egui::pos2(center.x, center.y + dy),
                        eframe::egui::pos2(center.x - half, center.y - dy),
                        eframe::egui::pos2(center.x + half, center.y - dy),
                    ],
                    tint(color),
                    eframe::egui::Stroke::NONE,
                ));
            }
        }

        // Track behind the handle, then the handle itself.
        let rounding = layout.handle.width() / 2.0;
        ui.painter().rect_filled(
            layout.track,
            rounding,
            tint(visuals.widgets.noninteractive.bg_fill),
        );
        let handle_color = if handle.dragged() {
            visuals.widgets.active.bg_fill
        } else if handle.hovered() {
            visuals.widgets.hovered.bg_fill
        } else {
            visuals.widgets.inactive.bg_fill
        };
        ui.painter()
            .rect_filled(layout.handle, rounding, tint(handle_color));
    }

    // Keep animating while the reveal is mid-flight.
    if hover_t > 0.0 && hover_t < 1.0 {
        ui.ctx().request_repaint();
    }
    scroll_request
}
