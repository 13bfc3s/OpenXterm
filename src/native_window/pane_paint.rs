//! Painting parts of a terminal pane: the bell, search results and
//! underline/bar cursors.

use super::*;

/// Note a bell rung since this pane was last drawn and return the cue to
/// show, scheduling the frames its fade or border needs.
///
/// The per-pane state lives in egui memory; a stray flash after a pane
/// reorder is harmless. Seeding `seen` with the current generation avoids
/// flashing for bells that rang while the tab was hidden.
pub(super) fn visual_bell(
    ui: &mut eframe::egui::Ui,
    terminal: &EmbeddedTerminal,
    pane_id: (usize, usize),
    bell_mode: crate::ui_prefs::TerminalBell,
    reduce_motion: bool,
) -> crate::controllers::motion::BellCue {
    let now = ui.input(|input| input.time);
    let bell_gen = terminal.bell_generation();
    let flash_id = ui.scope_id().with(("bell", pane_id));
    let (mut seen, mut rang_at) = ui
        .data(|data| data.get_temp::<(u64, f64)>(flash_id))
        .unwrap_or((bell_gen, f64::NEG_INFINITY));
    if bell_gen > seen {
        seen = bell_gen;
        rang_at = now;
    }
    ui.data_mut(|data| data.insert_temp(flash_id, (seen, rang_at)));
    let bell = crate::controllers::motion::bell_cue(bell_mode, now - rang_at, reduce_motion);
    match bell {
        crate::controllers::motion::BellCue::None => {}
        // One more frame, when the still border is due to go.
        crate::controllers::motion::BellCue::Border(_) if reduce_motion => ui
            .ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(
                (rang_at + crate::controllers::motion::BELL_BORDER_SECONDS - now).max(0.0),
            )),
        // Keep the fade animating until it reaches zero.
        crate::controllers::motion::BellCue::Border(_)
        | crate::controllers::motion::BellCue::Wash(_) => ui.ctx().request_repaint(),
    }
    bell
}

/// What the search bar asked of the active pane this frame: the match it
/// last showed (`None` for a new query), a step to the next (`Some(true)`,
/// newer) or previous match, and whether to scroll the current one into view.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SearchNav {
    pub(super) current: Option<usize>,
    pub(super) step: Option<bool>,
    pub(super) jump: bool,
}

/// Underline and bar cursors are painted over the rendered row; a block
/// cursor was already drawn by inverting its cell.
pub(super) fn paint_cursor_shape(
    ui: &eframe::egui::Ui,
    cursor: Option<(usize, usize)>,
    cursor_style: crate::term_screen::CursorStyle,
    row_rects: &[(usize, eframe::egui::Rect)],
    char_width: f32,
    theme: &crate::term_render::TermTheme,
) {
    let Some((line, col)) = cursor else {
        return;
    };
    if cursor_style != crate::term_screen::CursorStyle::Block {
        if let Some((_, rect)) = row_rects.iter().find(|(index, _)| *index == line) {
            let x = rect.left() + col as f32 * char_width;
            let shape = match cursor_style {
                crate::term_screen::CursorStyle::Underline => eframe::egui::Rect::from_min_size(
                    eframe::egui::pos2(x, rect.bottom() - 2.0),
                    eframe::egui::vec2(char_width, 2.0),
                ),
                _ => eframe::egui::Rect::from_min_size(
                    eframe::egui::pos2(x, rect.top()),
                    eframe::egui::vec2(2.0, rect.height()),
                ),
            };
            ui.painter().rect_filled(shape, 0.0, theme.foreground);
        }
    }
}
