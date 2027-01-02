//! Forwarding a terminal pane's pointer events to an application that asked
//! for mouse reporting (htop, less, tmux, vim). The decisions are in
//! `controllers::mouse_report`; this reads egui and writes the bytes.

use super::*;
use crate::controllers::mouse_report::{
    button_reports, held_button, motion_report, wheel_button, ButtonEdge,
};

/// Where the live screen sits in the pane, for mapping a pointer to a cell.
pub(super) struct PaneGrid {
    /// Index of the first line of the live screen among `row_rects`' lines.
    pub(super) live_start: usize,
    /// The text grid's width; the scrollbar gutter to its right is excluded.
    pub(super) grid_width: f32,
    pub(super) char_width: f32,
    pub(super) grid_cols: usize,
}

/// Encode and write this frame's button, wheel and motion reports.
///
/// `mouse` is `(mode, sgr)` from `EmbeddedTerminal::mouse_config`.
/// `forwarded_press` is the pane (if any) holding a forwarded primary press,
/// shared across panes so a release always pairs with its press.
#[allow(clippy::too_many_arguments)]
pub(super) fn report_mouse_to_app(
    ui: &mut eframe::egui::Ui,
    terminal: &mut EmbeddedTerminal,
    pane_id: (usize, usize),
    pointer_pos: Option<eframe::egui::Pos2>,
    row_rects: &[(usize, eframe::egui::Rect)],
    grid: PaneGrid,
    shift: bool,
    mouse: (crate::term_screen::MouseMode, bool),
    forwarded_press: &mut Option<(usize, usize)>,
) {
    use eframe::egui::PointerButton;
    let (mouse_mode, sgr_mouse) = mouse;
    let (buttons, wheel) = ui.input(|input| {
        let edge = |code, button| ButtonEdge {
            code,
            pressed: input.pointer.button_pressed(button),
            released: input.pointer.button_released(button),
        };
        (
            [
                edge(0, PointerButton::Primary),
                edge(1, PointerButton::Middle),
                edge(2, PointerButton::Secondary),
            ],
            // Ctrl+wheel is the font-zoom gesture; keep it away from the
            // application's wheel reporting.
            if input.modifiers.ctrl {
                0.0
            } else {
                wheel_travel(input)
            },
        )
    });
    let Some(pos) = pointer_pos else {
        return;
    };
    // The right bound matters as much as the left one: without it a click in
    // the scrollbar gutter would be encoded and sent to the application as a
    // click on the last column.
    let hit = row_rects
        .iter()
        .filter(|(line, _)| *line >= grid.live_start)
        .find(|(_, rect)| {
            pos.y >= rect.top()
                && pos.y <= rect.bottom()
                && pos.x >= rect.left()
                && pos.x <= rect.left() + grid.grid_width
        });
    let Some((line, rect)) = hit else {
        return;
    };
    let row = line - grid.live_start;
    let col = crate::controllers::pane_view::column_at(
        pos.x,
        rect.left(),
        grid.char_width,
        grid.grid_cols,
    );
    let mut send = |code: u8, press: bool| {
        terminal.write_input(&crate::term_screen::encode_mouse_event(
            code, col, row, press, sgr_mouse,
        ));
    };

    let (reports, still_forwarded) =
        button_reports(&buttons, shift, *forwarded_press == Some(pane_id));
    for report in &reports {
        send(report.code, report.press);
    }
    if reports.iter().any(|report| report.code == 0) {
        *forwarded_press = still_forwarded.then_some(pane_id);
    }
    if let Some(button) = wheel_button(wheel, shift) {
        send(button, true);
    }

    // Motion reporting. ?1002 wants it only while a button is held, ?1003
    // wants it always; ?1000 never does. The last cell is kept in egui's
    // per-pane temp data rather than on the app, so it stays out of the index
    // remapping every pane-keyed field needs.
    let held = held_button(&buttons, *forwarded_press == Some(pane_id));
    let motion = crate::term_screen::mouse_motion_button(mouse_mode, held);
    let motion_id = ui.scope_id().with(("mouse-motion-cell", pane_id));
    let last_cell = ui.data(|data| data.get_temp::<(usize, usize)>(motion_id));
    if let Some(button) = motion_report(motion, shift, last_cell, (col, row)) {
        send(button + crate::term_screen::MOTION_FLAG, true);
    }
    ui.data_mut(|data| data.insert_temp(motion_id, (col, row)));
}
