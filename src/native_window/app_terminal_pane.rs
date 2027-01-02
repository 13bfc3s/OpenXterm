//! Rendering one terminal pane; transcripts.

use super::*;

impl NativeWorkstationApp {
    /// Render one terminal pane: resize it to the pane area, forward
    /// `events` (empty for unfocused panes), draw the buffer through the
    /// theme (filtered by the lowercase `query` when non-empty), handle
    /// text selection, and report mouse input to applications that
    /// requested it. Returns (clicked, hovered, exit status line, hovered
    /// Ctrl+wheel zoom factor).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_terminal_pane(
        ui: &mut eframe::egui::Ui,
        terminal: &mut EmbeddedTerminal,
        events: &[eframe::egui::Event],
        query: &str,
        search_nav: SearchNav,
        theme: &crate::term_render::TermTheme,
        font: eframe::egui::FontId,
        highlight: bool,
        clipboard: crate::ui_prefs::ClipboardBindings,
        pane_id: (usize, usize),
        selection: &mut Option<TermSelection>,
        forwarded_press: &mut Option<(usize, usize)>,
        bell_mode: crate::ui_prefs::TerminalBell,
        reduce_motion: bool,
    ) -> PaneFrame {
        use eframe::egui::ScrollArea;

        let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        // A cell is a whole number of pixels, so box drawing joins up and no
        // column is blurred. The font's own advance seldom is one (8.43 px),
        // and egui draws it as it is, so each row is spaced onto these cells
        // as it is laid out: without that the text runs ahead of the grid the
        // mouse and the cursor use by almost half a pixel a character.
        let char_width = {
            let advance = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'm'));
            terminal_cell_width(advance, ui.ctx().pixels_per_point())
        };
        let available = ui.available_size();
        // The grid stops short of the scrollbar gutter, so the overlay bar has
        // real estate of its own and a press there cannot begin a selection.
        let cols = terminal_grid_cols(available.x, char_width, TERMINAL_SCROLLBAR_GUTTER);
        let rows = crate::controllers::pane_view::grid_rows(available.y, line_height);
        let now = std::time::Instant::now();
        if let Some(deadline) = terminal.request_size(cols, rows, now) {
            // Land a held-back width even if nothing else repaints after the
            // drag stops.
            ui.ctx()
                .request_repaint_after(deadline.saturating_duration_since(now));
        }

        // A finished pane has no process to type into; its keys pick from the
        // end-of-session menu instead.
        let end_action = if terminal.has_ended() {
            session_end_action(events)
        } else {
            forward_events(terminal, events);
            None
        };

        // Ctrl+Shift+C: the one clipboard chord that stays a clipboard action.
        // `terminal_input_events` rewrote the unshifted chord into ^C, so an
        // `Event::Copy` reaching here is the shifted one. Copying needs a
        // selection owned by *this* pane; without one the chord does nothing
        // rather than clearing the clipboard.
        if events
            .iter()
            .any(|event| matches!(event, eframe::egui::Event::Copy))
        {
            if let Some(current) = selection.filter(|s| (s.tab, s.pane) == pane_id && !s.is_empty())
            {
                let (start, end) = current.ordered();
                let text = terminal.text_in_range(start, end);
                if !text.is_empty() {
                    copy_text(ui.ctx(), text);
                }
            }
        }

        let exited = terminal.take_exit_notification().then(|| {
            let ending =
                crate::controllers::session_end::ending(terminal.program(), terminal.exit_code());
            terminal.show_local(&crate::controllers::session_end::session_end_banner(ending));
            crate::controllers::session_end::ending_status(terminal.title(), ending)
        });

        // Paint the theme background across the whole pane area.
        let bg_rect = ui.available_rect_before_wrap();
        ui.painter().rect_filled(bg_rect, 0.0, theme.background);
        // Nothing this pane draws may leave it. The scrollback's
        // partly-scrolled top row once painted its glyphs above the terminal's
        // own background and onto the tab strip, in the few pixels egui's
        // `ScrollArea` then let its content spill. Clamping the pane's clip to
        // the rect just filled bounds that, and every later overlay with it.
        ui.set_clip_rect(ui.clip_rect().intersect(bg_rect));

        // Visual bell: if the application rang BEL since this pane was last
        // drawn, remember the moment so a brief flash can fade over it. The
        // per-slot state lives in egui memory; a stray flash after a pane
        // reorder is harmless. Seeding `seen` with the current generation
        // avoids flashing for bells that rang while the tab was hidden.
        let bell = visual_bell(ui, terminal, pane_id, bell_mode, reduce_motion);

        let cursor = terminal.visible_cursor_in_lines();
        let cursor_style = terminal.cursor_style();
        // Block cursors invert their cell; underline/bar shapes are
        // painted over the rendered row instead.
        let block_cursor =
            cursor.filter(|_| cursor_style == crate::term_screen::CursorStyle::Block);
        // Translate stored selection endpoints across scrollback evictions
        // so the highlight stays glued to its content.
        let evicted_now = terminal.scrollback_evicted();
        if let Some(current) = selection.as_mut() {
            if (current.tab, current.pane) == pane_id && current.evicted != evicted_now {
                match crate::controllers::terminal_selection::shift_for_eviction(
                    current.anchor,
                    current.head,
                    current.evicted,
                    evicted_now,
                ) {
                    Some((anchor, head)) => {
                        current.anchor = anchor;
                        current.head = head;
                        current.evicted = evicted_now;
                    }
                    None => *selection = None,
                }
            }
        }
        let selection_range = selection
            .filter(|s| (s.tab, s.pane) == pane_id && !s.is_empty())
            .map(|s| s.ordered());
        // SGR blink: hide the glyph (keeping its background) on the off
        // half of a one-second cycle. A frame is scheduled for the next flip
        // only while blinking text is actually on screen.
        let blink_phase = ui.input(|input| input.time) % 1.0;
        let blink_hidden = crate::controllers::motion::blink_hidden(blink_phase, reduce_motion);
        let blink_seen = std::cell::Cell::new(false);
        let apply_blink = |line: &mut [crate::term_screen::Cell]| {
            for cell in line.iter_mut() {
                if cell.style.blink && !cell.is_wide_continuation() {
                    blink_seen.set(true);
                    if blink_hidden {
                        cell.clear_glyph();
                    }
                }
            }
        };
        let (grid_cols, grid_rows) = terminal.size();
        let (mouse_mode, sgr_mouse) = terminal.mouse_config();
        let total_lines = terminal.line_count();
        let live_start = total_lines.saturating_sub(grid_rows);
        // The screen alone while a full-screen program runs; see
        // controllers::pane_view.
        let shown = crate::controllers::pane_view::scrollable_lines(
            total_lines,
            grid_rows,
            terminal.alternate_screen_active(),
        );
        let mut row_rects: Vec<(usize, eframe::egui::Rect)> = Vec::new();
        ui.spacing_mut().item_spacing.y = 0.0;

        // Overlay-scrollbar state for this pane. `pinned` is our own
        // stick-to-bottom decision: egui recomputes its private
        // `scroll_stuck_to_end` from the offset every frame and re-pins to the
        // end *before* honoring a programmatic offset, so passing
        // `stick_to_bottom(true)` unconditionally would snap the handle back to
        // the bottom the instant a drag moved it. `requested` is an offset the
        // bar's own controls asked for on the previous frame.
        let scroll_id = ui.scope_id().with(("scroll-state", pane_id));
        let (pinned, requested) = ui
            .data(|data| data.get_temp::<(bool, Option<f32>)>(scroll_id))
            .unwrap_or((true, None));
        // Viewport metrics for the overlay bar, filled in by the branch that
        // actually owns a scrollback viewport.
        let scroll_view: Option<(f32, f32, eframe::egui::Rect)>;

        // Scrollback search: the matches among the lines this pane can scroll
        // through, and which is current. Recomputed only when the query, the
        // output or the shape of the scrollback changes, not every frame.
        let search = (!query.is_empty()).then(|| {
            use crate::controllers::terminal_search::{find_matches, initial, step, SearchMatch};
            type Cached = (String, u64, usize, usize, std::sync::Arc<Vec<SearchMatch>>);
            let key = ui.scope_id().with(("search-matches", pane_id));
            let generation = terminal.output_generation();
            let cached = ui.data(|data| data.get_temp::<Cached>(key));
            let matches = match cached {
                Some((cached_query, cached_generation, start, total, matches))
                    if cached_query == query
                        && cached_generation == generation
                        && start == shown.start
                        && total == total_lines =>
                {
                    matches
                }
                _ => {
                    let lines = terminal.styled_lines_range(shown.clone());
                    let matches = std::sync::Arc::new(find_matches(&lines, shown.start, query));
                    ui.data_mut(|data| {
                        data.insert_temp::<Cached>(
                            key,
                            (
                                query.to_string(),
                                generation,
                                shown.start,
                                total_lines,
                                std::sync::Arc::clone(&matches),
                            ),
                        );
                    });
                    matches
                }
            };
            let count = matches.len();
            let mut current = search_nav
                .current
                .filter(|current| *current < count)
                .unwrap_or_else(|| initial(count));
            if let Some(forward) = search_nav.step {
                current = step(current, count, forward);
            }
            (matches, current)
        });

        {
            // Virtualized: only the visible slice of scrollback is cloned
            // and laid out each frame. While the application owns the
            // mouse, wheel input is forwarded to it instead of scrolling
            // the viewport.
            //
            // egui's own scrollbar is hidden outright rather than merely
            // styled away: with `AlwaysHidden` it never registers its
            // scrollbar widget, so it cannot lose the hit test to the
            // pane-wide selection interact registered below it. The custom
            // overlay bar takes its place.
            let mut area = ScrollArea::vertical()
                .id_salt(("terminal-pane", pane_id))
                .scroll_bar_visibility(
                    eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
                )
                .stick_to_bottom(pinned)
                // The wheel is handled below, a whole line at a time; egui's
                // own scrolling moves by pixels and stops mid-line.
                .scroll_source(eframe::egui::scroll_area::ScrollSource::NONE)
                .auto_shrink([false; 2]);
            if let Some(offset) = requested {
                area = area.vertical_scroll_offset(offset);
            }
            let widths =
                std::cell::RefCell::new(crate::term_render::DrawnWidths::new(font.clone()));
            let output = area.show_rows(ui, line_height, shown.len(), |ui, range| {
                let range = shown.start + range.start..shown.start + range.end;
                let start = range.start;
                let mut window = terminal.styled_lines_range(range);
                for (offset, line) in window.iter_mut().enumerate() {
                    let line_index = start + offset;
                    if highlight {
                        crate::term_render::highlight_cells(line);
                    }
                    apply_blink(line);
                    crate::term_render::invert_selected_cells(line, line_index, selection_range);
                    crate::term_render::invert_cursor_cell(line, line_index, block_cursor);
                    if let Some((matches, current)) = &search {
                        let first = matches.partition_point(|found| found.line < line_index);
                        let marks: Vec<(usize, usize, bool)> = matches[first..]
                            .iter()
                            .enumerate()
                            .take_while(|(_, found)| found.line == line_index)
                            .map(|(at, found)| (found.start, found.end, first + at == *current))
                            .collect();
                        crate::term_render::mark_search_matches(line, &marks);
                    }
                    let response = ui.label(ui.fonts_mut(|fonts| {
                        let fonts = std::cell::RefCell::new(fonts);
                        crate::term_render::line_layout_on_grid(
                            line,
                            font.clone(),
                            theme,
                            Some(&crate::term_render::CellGrid {
                                cell_width: char_width,
                                advance: &|text| {
                                    widths.borrow_mut().of(&mut fonts.borrow_mut(), text)
                                },
                            }),
                        )
                    }));
                    row_rects.push((line_index, response.rect));
                }
            });
            if blink_seen.get() && !reduce_motion {
                let to_flip = 0.5 - (blink_phase % 0.5);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(to_flip));
            }
            scroll_view = Some((
                output.state.clamped_offset().y,
                output.content_size.y,
                output.inner_rect,
            ));
        }

        // Paint non-block cursor shapes over the rendered row.
        paint_cursor_shape(ui, cursor, cursor_style, &row_rects, char_width, theme);

        let pane_rect = ui.min_rect();
        // Claim primary-button drag gestures for terminal selection. Reading
        // global pointer state without an interactive response can leave the
        // scroll area as the gesture owner, so release-to-copy never fires.
        let pane_response = ui.interact(
            pane_rect,
            ui.scope_id().with(("pane-interaction", pane_id)),
            terminal_selection_sense(),
        );
        // Clicking the terminal takes the keyboard back. A file pane claims
        // egui focus so that Delete reaches it instead of the shell, and
        // nothing else would hand it back: `show_terminal` only re-requests
        // focus when *nothing* has it, and egui gives focus on a click only to
        // text fields. Without this the terminal would go permanently deaf
        // after one click in the files pane.
        if pane_response.clicked() {
            let keyboard = terminal_keyboard_id();
            ui.ctx().memory_mut(|memory| memory.request_focus(keyboard));
        }
        let (pointer_pos, pressed, down, released, shift, double, triple) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.primary_released(),
                input.modifiers.shift,
                input
                    .pointer
                    .button_double_clicked(eframe::egui::PointerButton::Primary),
                input
                    .pointer
                    .button_triple_clicked(eframe::egui::PointerButton::Primary),
            )
        });
        // A selection being dragged follows the pointer wherever it goes,
        // the tab strip or outside the window included: that is how it
        // reaches past the pane's edge to scroll.
        let raw_pointer_pos = pointer_pos;
        // The pointer only counts while the pane is what it is over. Raw
        // positions ignore the windows drawn on top, so dragging Settings or
        // the shortcuts list around selected terminal text underneath it,
        // and the wheel inside them scrolled the terminal.
        let pointer_pos = pointer_pos.filter(|pos| {
            ui.ctx()
                .layer_id_at(*pos)
                .is_none_or(|layer| layer == ui.layer_id())
        });
        // Ctrl+wheel (or pinch) over the pane zooms the terminal font,
        // Workstation-style. Shifted wheel input is the UI-scale gesture
        // handled globally, so it is ignored here. egui routes Ctrl+wheel
        // into its zoom tracking rather than scroll deltas, so the scroll
        // viewport does not move while zooming.
        let wheel_zoom = ui.input(|input| {
            if input.modifiers.shift {
                1.0
            } else {
                input.zoom_delta()
            }
        });
        let wheel_zoom = (wheel_zoom != 1.0
            && pointer_pos.is_some_and(|pos| pane_rect.contains(pos)))
        .then_some(wheel_zoom);

        // Hit-test a pointer position to a cell. The x bound keeps scrollbar
        // drags (right of the text grid, in the reserved gutter) from starting
        // a selection that would clobber the clipboard. This only works because
        // `cols` subtracts the gutter above; while the grid spanned the pane's
        // full width the bound sat at the pane edge and excluded nothing.
        let grid_width = grid_cols as f32 * char_width.max(1.0);
        let cell_at = |pos: eframe::egui::Pos2| {
            row_rects
                .iter()
                .find(|(_, rect)| {
                    pos.y >= rect.top()
                        && pos.y <= rect.bottom()
                        && pos.x >= rect.left()
                        && pos.x <= rect.left() + grid_width
                })
                .map(|(line, rect)| {
                    let col = crate::controllers::pane_view::column_at(
                        pos.x,
                        rect.left(),
                        char_width,
                        grid_cols,
                    );
                    (*line, col)
                })
        };

        // The nearest visible cell to `pos`, for a drag that has left the
        // text: above the first row is that row, below the last is the last,
        // and left or right of the grid is its first or last column.
        let cell_at_clamped = |pos: eframe::egui::Pos2| {
            let first = row_rects.first()?.1;
            let last = row_rects.last()?.1;
            let y = pos.y.clamp(first.top(), last.bottom() - 0.5);
            let x = pos.x.clamp(first.left(), first.left() + grid_width - 0.5);
            cell_at(eframe::egui::pos2(x, y))
        };
        // Lines to scroll this frame because a selection is dragged past the
        // top or bottom; applied with the wheel's scrolling below.
        let mut edge_scroll_lines = 0;
        // Whether a selection is being dragged above the top this frame.
        let mut edge_scrolling_up = false;

        // Ctrl+click follows an http(s) link under the pointer. Detection
        // runs on the clicked line's text via the shared URL matcher; the
        // decision to confirm/open is made by the caller.
        let ctrl = ui.input(|input| input.modifiers.ctrl);
        let mut link_click: Option<String> = None;
        if ctrl && pressed && query.is_empty() {
            if let Some((line, col)) = pointer_pos
                .filter(|pos| pane_rect.contains(*pos))
                .and_then(cell_at)
            {
                // `col` is a grid cell column, so feed url_at a string with
                // exactly one base glyph per cell (matching highlight_cells).
                // Using the copy text here would misplace the span, because
                // combining marks and wide characters make its char indices
                // drift from cell columns.
                if let Some(row) = terminal
                    .styled_lines_range(line..line + 1)
                    .into_iter()
                    .next()
                {
                    let text: String = row.iter().map(|cell| cell.character).collect();
                    link_click = crate::term_render::url_at(&text, col);
                }
            }
        }

        // Text selection: drag with the primary button (Shift bypasses an
        // application's mouse reporting, as in xterm). Search mode
        // reorders lines, so selection is only tracked while unfiltered.
        // Ctrl+click is reserved for link following, never selection.
        let selection_allowed = query.is_empty()
            && !ctrl
            && (mouse_mode == crate::term_screen::MouseMode::Off || shift);
        if selection_allowed && (double || triple) {
            if let Some(cell) = pointer_pos
                .filter(|pos| pane_rect.contains(*pos))
                .and_then(cell_at)
            {
                select_word_or_line(
                    ui,
                    terminal,
                    selection,
                    pane_id,
                    cell,
                    triple,
                    evicted_now,
                    clipboard.copy_on_select,
                );
            }
        } else if selection_allowed {
            if pressed {
                if let Some(cell) = pointer_pos
                    .filter(|pos| pane_rect.contains(*pos))
                    .and_then(cell_at)
                {
                    use crate::controllers::terminal_selection::{press_action, PressAction};
                    let in_pane = selection
                        .as_ref()
                        .is_some_and(|current| (current.tab, current.pane) == pane_id);
                    match (press_action(shift, in_pane), selection.as_mut()) {
                        // Shift+click: the anchor stays, the end moves here.
                        (PressAction::Extend, Some(current)) => {
                            current.head = cell;
                            current.dragging = true;
                        }
                        _ => {
                            *selection = Some(TermSelection {
                                tab: pane_id.0,
                                pane: pane_id.1,
                                anchor: cell,
                                head: cell,
                                dragging: true,
                                evicted: evicted_now,
                            });
                        }
                    }
                }
            }
            if let Some(current) = selection.as_mut() {
                if (current.tab, current.pane) == pane_id && current.dragging {
                    if down {
                        if let Some(pos) = raw_pointer_pos {
                            if let Some(cell) = cell_at(pos).or_else(|| cell_at_clamped(pos)) {
                                current.head = cell;
                            }
                            if let Some((_, _, inner_rect)) = scroll_view {
                                use crate::controllers::terminal_selection::{
                                    autoscroll_speed, autoscroll_step,
                                };
                                let speed = autoscroll_speed(
                                    pos.y,
                                    inner_rect.top(),
                                    inner_rect.bottom(),
                                    line_height,
                                );
                                let carry_id =
                                    ui.scope_id().with(("selection-scroll-carry", pane_id));
                                let carry = ui
                                    .data(|data| data.get_temp::<f32>(carry_id))
                                    .unwrap_or(0.0);
                                let dt = ui.input(|input| input.stable_dt);
                                let (lines, rest) = autoscroll_step(speed, dt, carry);
                                ui.data_mut(|data| data.insert_temp(carry_id, rest));
                                edge_scroll_lines = lines;
                                edge_scrolling_up = speed < 0.0;
                                // Frames keep coming while the pointer is held
                                // outside, even when it does not move.
                                if speed != 0.0 {
                                    ui.ctx().request_repaint();
                                }
                            }
                        }
                    }
                    if released {
                        current.dragging = false;
                    }
                    // The primary selection always follows a finished
                    // selection; the clipboard only with copy-on-select.
                    if let Some(text) = copy_terminal_selection_on_release(
                        true,
                        released,
                        current.anchor,
                        current.head,
                        || terminal.text_in_range(current.anchor, current.head),
                    ) {
                        set_primary_selection(&text);
                        if clipboard.copy_on_select {
                            copy_text(ui.ctx(), text);
                        }
                    }
                }
            }
        }

        // Alternate scroll: with no mouse reporting but a full-screen app
        // on the alternate screen (less, man), wheel input becomes arrow
        // keys so scrolling behaves as users expect.
        if mouse_mode == crate::term_screen::MouseMode::Off
            && terminal.alternate_screen_active()
            && query.is_empty()
        {
            alternate_scroll(ui, terminal, pointer_pos, pane_rect);
        }

        // Mouse paste, and the pane menu it displaces. Both are suppressed
        // while an application owns the mouse (vim, htop), which still needs
        // the raw button events reported to it.
        let app_owns_mouse = mouse_mode != crate::term_screen::MouseMode::Off;
        let shift_held = ui.input(|input| input.modifiers.shift);
        let mouse_paste = clipboard.mouse_paste;
        let paste_source = [
            eframe::egui::PointerButton::Secondary,
            eframe::egui::PointerButton::Middle,
        ]
        .into_iter()
        .filter(|button| pane_response.clicked_by(*button))
        .find_map(|button| mouse_paste_source(mouse_paste, button, shift_held, app_owns_mouse));
        // Handed back rather than written, so it passes the same paste check
        // as the keyboard chord.
        let pasted = match paste_source {
            Some(MousePasteSource::Clipboard) => Self::clipboard_text(),
            // Without a primary selection (some Wayland compositors offer
            // none to this app), the clipboard is the next best thing.
            Some(MousePasteSource::Selection) => {
                primary_selection_text().or_else(Self::clipboard_text)
            }
            None => None,
        };
        // A paste is typed into this pane, so the keyboard follows it, as it
        // does a left click.
        if pasted.is_some() {
            let keyboard = terminal_keyboard_id();
            ui.ctx().memory_mut(|memory| memory.request_focus(keyboard));
        }

        // With right-click bound to paste, the menu moves to Shift+right-click.
        // `context_menu` opens on any secondary click, so it is only attached
        // on the shifted one - and stays attached while the menu is open, or
        // egui would close it again on the very next frame.
        pane_context_menu(
            ui,
            &pane_response,
            terminal,
            selection,
            pane_id,
            PaneMenuMode {
                mouse_paste,
                app_owns_mouse,
                shift_held,
            },
            (total_lines, grid_cols, evicted_now),
        );

        // Forward pointer events to applications that requested mouse
        // reporting (htop, less, tmux). Shift reserves new presses for
        // selection, but a release always pairs with a press that was
        // actually forwarded, so toggling Shift mid-drag cannot leave the
        // application with a stuck button.
        if mouse_mode != crate::term_screen::MouseMode::Off && query.is_empty() {
            report_mouse_to_app(
                ui,
                terminal,
                pane_id,
                pointer_pos,
                &row_rects,
                PaneGrid {
                    live_start,
                    grid_width,
                    char_width,
                    grid_cols,
                },
                shift,
                (mouse_mode, sgr_mouse),
                forwarded_press,
            );
        }

        // Overlay scrollbar. egui's own bar is disabled above, so this is the
        // pane's only scrollbar; it is registered *after* the pane-wide
        // selection interact so its handle and arrows win the hit test rather
        // than losing every press to the selection gesture. It stays fully
        // hidden at rest and fades in a drag handle plus up/down arrow buttons
        // while the pointer is anywhere in the pane.
        //
        // Suppressed while an application owns the mouse or drives the
        // alternate screen (less, vim, htop): there is no scrollback viewport
        // to move in either case, and the wheel is already being translated
        // into arrow keys further up.
        let mut scroll_request: Option<f32> = None;
        let mut next_pinned = pinned;
        let bar_active =
            mouse_mode == crate::term_screen::MouseMode::Off && !terminal.alternate_screen_active();
        if let Some((offset, content_height, inner_rect)) = scroll_view.filter(|_| bar_active) {
            scroll_request = overlay_scrollbar(
                ui,
                pane_id,
                pane_rect,
                pointer_pos,
                line_height,
                edge_scroll_lines,
                (offset, content_height, inner_rect),
            );
        }

        // A new query or a step to another match brings the current match to
        // the middle of the pane.
        if let (Some((matches, current)), Some((_, content_height, inner_rect))) =
            (&search, scroll_view)
        {
            if search_nav.jump || search_nav.step.is_some() {
                if let Some(found) = matches.get(*current) {
                    let row = found.line.saturating_sub(shown.start) as f32 * line_height;
                    let target = (row - inner_rect.height() / 2.0 + line_height / 2.0)
                        .clamp(0.0, max_scroll_offset(content_height, inner_rect.height()));
                    scroll_request = Some(target);
                }
            }
        }

        // Typing, pasting, or cursor-key navigation snaps the viewport back to
        // the active line, so input never lands somewhere the user cannot see.
        // Applied after the scrollbar's own controls so an actual keystroke
        // wins the frame, and outside the bar's gating so it still works while
        // an application owns the mouse.
        if let Some((offset, content_height, inner_rect)) = scroll_view {
            if events_request_scroll_to_bottom(events) {
                scroll_request = Some(max_scroll_offset(content_height, inner_rect.height()));
            }
            // Re-pin to the live edge whenever the viewport ends up at the
            // bottom, so new output resumes following without any explicit
            // "jump to end" action.
            let resolved = scroll_request.unwrap_or(offset);
            next_pinned = scroll_pinned_to_bottom(
                resolved,
                content_height,
                inner_rect.height(),
                line_height.max(1.0),
            );
            // One line up from the end still counts as the end, which would
            // re-pin and snap a selection drag back down every frame.
            if edge_scrolling_up {
                next_pinned = false;
            }
        }
        ui.data_mut(|data| data.insert_temp(scroll_id, (next_pinned, scroll_request)));
        if scroll_request.is_some() {
            ui.ctx().request_repaint();
        }

        // The bell, painted last so it is over the text: a border in the
        // foreground color, or a wash of it over the whole pane.
        match bell {
            crate::controllers::motion::BellCue::Wash(alpha) => {
                let color = translucent(theme.foreground, 0.35 * alpha);
                ui.painter().rect_filled(bg_rect, 0.0, color);
            }
            crate::controllers::motion::BellCue::Border(alpha) => {
                let color = theme.foreground.gamma_multiply(alpha);
                ui.painter().rect_stroke(
                    bg_rect.shrink(1.5),
                    0.0,
                    eframe::egui::Stroke::new(3.0_f32, color),
                    eframe::egui::StrokeKind::Middle,
                );
            }
            crate::controllers::motion::BellCue::None => {}
        }

        // Click anywhere in the pane with any button, or paste into it,
        // focuses it. Hovering
        // identifies the authority for an external file drop without trusting
        // stale focus.
        let hovered = pointer_pos.is_some_and(|pos| pane_rect.contains(pos));
        let any_pressed = ui.input(|input| input.pointer.any_pressed());
        let clicked = crate::controllers::pane_layout::pane_takes_focus(
            any_pressed && hovered,
            pasted.is_some(),
        );
        PaneFrame {
            clicked,
            hovered,
            exit_status: exited,
            wheel_zoom,
            link: link_click,
            mouse_paste: pasted,
            end_action,
            search: search.map(|(matches, current)| (current, matches.len())),
        }
    }

    /// Give a panel a lit surface: a vertical gradient over its own fill plus a
    /// hairline highlight along the top edge.
    ///
    /// Painted behind the panel's contents, so widgets sit on top untouched.
    /// A no-op when gradients are switched off, which leaves egui's flat fill.
    pub(super) fn paint_surface(ui: &mut eframe::egui::Ui, gradients: bool) {
        if !gradients {
            return;
        }
        let visuals = ui.visuals();
        let dark = visuals.dark_mode;
        let base = visuals.panel_fill;
        let rect = ui.max_rect().expand2(PANEL_INNER_MARGIN);
        let (top, bottom) = gradient_stops(base, dark, GRADIENT_STRENGTH);
        // Behind everything else this panel draws.
        let mut painter = ui.painter().clone();
        painter.set_layer_id(eframe::egui::LayerId::background());
        paint_vertical_gradient(&painter, rect, top, bottom);
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            eframe::egui::Stroke::new(1.0_f32, highlight_stroke_color(dark)),
        );
    }

    /// The full transcript of `index`'s focused pane: scrollback plus the live
    /// screen, one line per row.
    pub(super) fn terminal_transcript(&self, index: usize) -> Option<(String, String)> {
        let tab = self.terminal_tabs.get(index)?;
        let pane = self.terminals.get(tab.active_terminal()?)?;
        let title = tab
            .custom_title
            .clone()
            .unwrap_or_else(|| pane.display_title());
        let mut text = pane.lines().join("\n");
        text.push('\n');
        Some((title, text))
    }

    /// Write the focused pane's transcript to the configured storage folder,
    /// defaulting to the user's home directory.
    ///
    /// There is no file-picker dependency in this project, so the destination is
    /// derived and then reported rather than chosen - the folder comes from
    /// Settings and the status line names the exact path, so the file is never
    /// just "saved somewhere".
    pub(super) fn save_terminal_text(&mut self, index: usize) {
        let Some((title, text)) = self.terminal_transcript(index) else {
            self.notices.error("no terminal to save".to_string());
            return;
        };
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        let Some(dir) = self.prefs.transcript_dir() else {
            self.notices
                .error("cannot determine where to save".to_string());
            return;
        };
        // The folder may be one the user just typed and that does not exist yet.
        if let Err(error) = std::fs::create_dir_all(&dir) {
            self.notices
                .error(format!("could not create {}: {error}", dir.display()));
            return;
        }
        let path = dir.join(terminal_text_filename(&title, secs));
        // Owner-only: a session's output can hold anything it printed,
        // tokens and passwords included.
        match crate::secure_storage::write_private_atomic(&path, text.as_bytes()) {
            Ok(()) => {
                self.model.status = format!("Saved terminal text to {}", path.display());
                self.notices.acknowledge_all();
            }
            Err(error) => self
                .notices
                .error(format!("could not save to {}: {error}", path.display())),
        }
    }

    /// Pipe the focused pane's transcript to the system print spooler.
    pub(super) fn print_terminal_text(&mut self, index: usize) {
        let Some((_, text)) = self.terminal_transcript(index) else {
            self.notices.error("no terminal to print".to_string());
            return;
        };
        let argv = match print_transcript_argv(&available_print_tools()) {
            Ok(argv) => argv,
            Err(error) => {
                self.notices.error(error);
                return;
            }
        };
        let tool = &argv[0];
        // Hand the text over on stdin so nothing is written to disk.
        use std::io::Write;
        let spawned = std::process::Command::new(tool)
            .args(&argv[1..])
            .stdin(std::process::Stdio::piped())
            .spawn();
        match spawned {
            Ok(mut child) => {
                let wrote = child
                    .stdin
                    .as_mut()
                    .map(|stdin| stdin.write_all(text.as_bytes()));
                drop(child.stdin.take());
                match wrote {
                    Some(Ok(())) => {
                        self.model.status = format!("Sent terminal text to {tool}");
                        self.notices.acknowledge_all();
                    }
                    _ => self.notices.error(format!("could not write to {tool}")),
                }
            }
            Err(error) => self.notices.error(format!("could not run {tool}: {error}")),
        }
    }

    /// Hand a local file or folder to the desktop's default application. The
    /// child is reaped on its own thread: `xdg-open` returns once it has
    /// handed off, but nothing here should wait for it.
    pub(super) fn open_with_desktop(&mut self, path: &std::path::Path) {
        let argv = crate::launchers::open_with_desktop_argv(path);
        match std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(error) => self.notices.error(format!(
                "could not open {}: {error} (is xdg-utils installed?)",
                path.display()
            )),
        }
    }
}
