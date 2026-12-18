//! The terminal pane's context menu, word/line selection and alternate scroll.

use super::*;

/// What decides whether the pane menu may open this frame.
pub(super) struct PaneMenuMode {
    pub(super) mouse_paste: crate::ui_prefs::MousePaste,
    /// An application has mouse reporting on; it gets the raw buttons.
    pub(super) app_owns_mouse: bool,
    pub(super) shift_held: bool,
}

/// The pane's right-click menu: copy, select all, clear selection, clear
/// scrollback.
///
/// With right-click bound to paste, the menu moves to Shift+right-click.
/// `context_menu` opens on any secondary click, so it is only attached on the
/// shifted one, and stays attached while the menu is open, or egui would close
/// it again on the very next frame. `extent` is `(total_lines, grid_cols,
/// evicted_now)` for Select all.
pub(super) fn pane_context_menu(
    ui: &mut eframe::egui::Ui,
    pane_response: &eframe::egui::Response,
    terminal: &mut EmbeddedTerminal,
    selection: &mut Option<TermSelection>,
    pane_id: (usize, usize),
    mode: PaneMenuMode,
    extent: (usize, usize, u64),
) {
    let PaneMenuMode {
        mouse_paste,
        app_owns_mouse,
        shift_held,
    } = mode;
    let (total_lines, grid_cols, evicted_now) = extent;
    let menu_armed_id = ui.make_persistent_id(("pane-menu-armed", pane_id));
    let menu_needs_shift = matches!(mouse_paste, crate::ui_prefs::MousePaste::Right);
    let mut menu_armed: bool = ui
        .data(|data| data.get_temp(menu_armed_id))
        .unwrap_or(false);
    if menu_needs_shift
        && shift_held
        && pane_response.clicked_by(eframe::egui::PointerButton::Secondary)
    {
        menu_armed = true;
    }
    let allow_menu = !app_owns_mouse && (!menu_needs_shift || menu_armed);
    if allow_menu {
        let menu = pane_response.context_menu(|ui| {
            let has_selection = selection
                .filter(|s| (s.tab, s.pane) == pane_id && !s.is_empty())
                .is_some();
            if ui
                .add_enabled(has_selection, eframe::egui::Button::new("Copy selection"))
                .clicked()
            {
                if let Some(current) = selection.filter(|s| !s.is_empty()) {
                    let (start, end) = current.ordered();
                    let text = terminal.text_in_range(start, end);
                    ui.output_mut(|out| out.copied_text = text);
                }
                ui.close_menu();
            }
            if ui.button("Select all").clicked() {
                *selection = Some(TermSelection {
                    tab: pane_id.0,
                    pane: pane_id.1,
                    anchor: (0, 0),
                    head: (total_lines.saturating_sub(1), grid_cols.saturating_sub(1)),
                    dragging: false,
                    evicted: evicted_now,
                });
                ui.close_menu();
            }
            if ui.button("Clear selection").clicked() {
                *selection = None;
                ui.close_menu();
            }
            ui.separator();
            if ui
                .button("Clear scrollback")
                .on_hover_text("Drop this pane's history; the live screen stays")
                .clicked()
            {
                terminal.clear_scrollback();
                ui.close_menu();
            }
        });
        // Stay armed for as long as the menu is actually open.
        menu_armed = menu.is_some();
    } else {
        menu_armed = false;
    }
    ui.data_mut(|data| data.insert_temp(menu_armed_id, menu_armed));
}

/// Double-click selects the word under `cell`, triple-click the whole line;
/// the text goes to the primary selection, and to the clipboard with
/// copy-on-select.
#[allow(clippy::too_many_arguments)]
pub(super) fn select_word_or_line(
    ui: &mut eframe::egui::Ui,
    terminal: &mut EmbeddedTerminal,
    selection: &mut Option<TermSelection>,
    pane_id: (usize, usize),
    cell: (usize, usize),
    triple: bool,
    evicted_now: u64,
    copy_on_select: bool,
) {
    let (line, col) = cell;
    let row = terminal
        .styled_lines_range(line..line + 1)
        .into_iter()
        .next()
        .unwrap_or_default();
    let span = if triple {
        // Whole line.
        (!row.is_empty()).then(|| (0, row.len().saturating_sub(1)))
    } else {
        word_span(&row, col)
    };
    if let Some((from, to)) = span {
        let new_selection = TermSelection {
            tab: pane_id.0,
            pane: pane_id.1,
            anchor: (line, from),
            head: (line, to),
            dragging: false,
            evicted: evicted_now,
        };
        *selection = Some(new_selection);
        let text = terminal.text_in_range((line, from), (line, to));
        set_primary_selection(&text);
        if copy_on_select {
            ui.output_mut(|out| out.copied_text = text);
        }
    }
}

/// Alternate scroll: with no mouse reporting but a full-screen app on the
/// alternate screen (less, man), wheel input becomes arrow keys so scrolling
/// behaves as users expect.
pub(super) fn alternate_scroll(
    ui: &mut eframe::egui::Ui,
    terminal: &mut EmbeddedTerminal,
    pointer_pos: Option<eframe::egui::Pos2>,
    pane_rect: eframe::egui::Rect,
) {
    // Ctrl+wheel is the font-zoom gesture (raw_scroll_delta still
    // reports it), so it must not also scroll the application.
    let wheel = ui.input(|input| {
        if input.modifiers.ctrl {
            0.0
        } else {
            input.raw_scroll_delta.y
        }
    });
    if wheel != 0.0 && pointer_pos.is_some_and(|pos| pane_rect.contains(pos)) {
        let key: &[u8] = if wheel > 0.0 { b"\x1b[A" } else { b"\x1b[B" };
        for _ in 0..3 {
            terminal.write_key(key);
        }
    }
}
