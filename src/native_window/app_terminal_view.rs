//! The terminal tab view and host stats bar.

use super::*;

impl NativeWorkstationApp {
    pub(super) fn show_terminal(
        &mut self,
        ui: &mut eframe::egui::Ui,
        index: usize,
    ) -> Option<usize> {
        use eframe::egui::Event;

        let query = self.terminal_view.search.trim().to_lowercase();
        // Bail on a stale tab index; the pane controls themselves live in
        // the top toolbar so the terminal reaches the tab strip.
        self.terminal_tabs.get(index)?;

        let events = self.take_terminal_input(ui, index);

        let custom_themes: Vec<crate::term_render::TermTheme> = self
            .prefs
            .custom_themes
            .iter()
            .map(crate::ui_prefs::CustomThemeConfig::to_theme)
            .collect();
        let tab_profile = self
            .terminal_tabs
            .get(index)
            .and_then(|tab| tab.profile.clone());
        let (theme_name, font_size) = self.prefs.effective_appearance(tab_profile.as_deref());
        // A profile's own font, when it is installed and registered; egui
        // panics on a family it was never given, so an unregistered one (a
        // font removed since, or one still loading) falls back to the
        // terminal font.
        let font = {
            let family = self
                .prefs
                .profile_font_family(tab_profile.as_deref())
                .map(|name| crate::terminal_fonts::profile_font_family(&name))
                .filter(|family| ui.fonts(|fonts| fonts.families().contains(family)))
                .unwrap_or(eframe::egui::FontFamily::Monospace);
            eframe::egui::FontId::new(font_size, family)
        };
        let theme = crate::term_render::theme_by_name(&theme_name, &custom_themes);
        let theme = &theme;
        let highlight = self.prefs.highlight_output;
        let clipboard = self.prefs.clipboard_bindings();
        let bell_mode = self.prefs.terminal_bell;
        let reduce_motion = self.reduce_motion();
        let lock_dividers = self.prefs.lock_panel_resizing;
        let lock_font_zoom = self.prefs.lock_terminal_font_zoom;
        // Each pane's own session color, for the tab it wears and the border
        // that tab sits on. Read before the tab list is borrowed mutably.
        let pane_accents = self.pane_accent_colors(index);
        // What a pane's picker may offer: every *other* tab that is a single
        // terminal. Built before the tab list is borrowed, and by index rather
        // than by reference, because binding one removes it from the strip.
        let pickable: Vec<(usize, String)> = self
            .terminal_tabs
            .iter()
            .enumerate()
            .filter(|(other, tab)| *other != index && !tab.is_split && tab.bound().len() == 1)
            // Numbered as the tab strip numbers them: two local shells are
            // both "Local", and the picker listed "Local" twice with no way
            // to tell which was which.
            .map(|(other, tab)| {
                (
                    other,
                    numbered_tab_title(other, &tab.tab_label(&self.terminals)),
                )
            })
            .collect();
        let pickable = &pickable;
        let mut bind_request: Option<(usize, usize)> = None;
        let mut unbind_request: Option<usize> = None;
        let mut exclude_request: Option<(usize, bool)> = None;
        let mut maximize_request: Option<usize> = None;
        let mut close_pane_request: Option<usize> = None;
        let mut spawn_request: Option<usize> = None;
        // What the search bar asked of the active pane; read once, before the
        // field borrows below.
        let search_nav = SearchNav {
            current: self.terminal_view.search_current,
            step: self.terminal_view.search_step.take(),
            jump: std::mem::take(&mut self.terminal_view.search_jump),
        };
        let mut search_status: Option<(usize, usize)> = None;
        let selection = &mut self.terminal_view.selection;
        let forwarded_press = &mut self.terminal_view.forwarded_mouse_press;
        // A disjoint field borrow from the tab list below, which is what lets
        // the draw loop hold both: the layout reads the tab, the panes resolve
        // their terminals here.
        let store = &mut self.terminals;
        let tab = self.terminal_tabs.get_mut(index)?;
        let active = tab.active_pane_index();
        tab.active_pane = active;
        let pane_count = tab.panes.len();
        let mut clicked_pane = None;
        let mut hovered_pane = None;
        let mut exited: Vec<String> = Vec::new();
        let mut ended_pane = None;
        let mut font_wheel_zoom: Option<f32> = None;
        let mut follow_link: Option<String> = None;
        let mut mouse_pastes: Vec<(TerminalId, String)> = Vec::new();
        let orientation = tab.orientation;
        let is_split = tab.is_split;
        let tab_broadcast = tab.is_split && tab.broadcast;
        let maximize_active = pane_maximize_active(tab.maximized, pane_count);
        // Whether a pane wears a tab of its own and a border framing its
        // terminal. A lone pane in a session tab wears neither: the strip's
        // own tab is already sitting on it. A split tab always does, even at
        // one pane — it has a picker to offer, and in a grid that pane sits
        // beside blank cells that are drawn, where the one without a border
        // would read as the mistake.
        let pane_chrome = pane_count > 1 || is_split;
        let mut render_pane = |ui: &mut eframe::egui::Ui, pane_index: usize, cell: Pane| {
            let slot = cell.bound;
            let is_active = pane_index == active;
            // A split gives every pane a tab of its own: rounded top, flat
            // bottom, sitting directly on the border that frames the
            // terminal under it, both drawn in that pane's session colour.
            // The two together read as one tabbed document, which is what
            // tells the panes apart and says which one has the keyboard —
            // the focused pane wears the vivid fill, the others the tint an
            // inactive strip tab uses.
            //
            // A lone pane gets neither. The strip's own tab is already
            // sitting on it, and the terminal keeps the height.
            ui.spacing_mut().item_spacing.y = 0.0;
            // Read before the terminal is taken mutably below. A blank pane
            // still names itself, so the slot is identifiable and pickable.
            // An empty slot names the thing to do with it rather than its
            // state. "Blank" is accurate and tells a first-time reader nothing
            // about the fact that this label is the control that fills it.
            let pane_title = slot.and_then(|id| store.get(id)).map_or_else(
                || {
                    if is_split {
                        "Choose a session".to_string()
                    } else {
                        "Blank".to_string()
                    }
                },
                EmbeddedTerminal::display_title,
            );
            let accent = pane_accents.get(pane_index).copied().flatten();
            let modern = skin(ui.ctx());
            let (chrome, border) = match (&modern, is_active) {
                (Some(skin), _) => (
                    tab_fill(skin, accent, is_active, false),
                    if is_active {
                        // It frames the terminal, so that is what it has to
                        // stand out from: a light scheme's accent can be as
                        // dark as the terminal is.
                        let accent = accent.map_or(skin.accent, |[r, g, b]| {
                            eframe::egui::Color32::from_rgb(r, g, b)
                        });
                        mark_on(theme.background, accent)
                    } else {
                        skin.hairline
                    },
                ),
                (None, true) => {
                    let fill = active_tab_fill(ui.visuals(), accent);
                    (fill, fill)
                }
                (None, false) => {
                    let fill = inactive_tab_fill(ui.visuals(), accent);
                    (fill, fill)
                }
            };
            if pane_chrome {
                // Clicking the bare part of a pane's tab focuses the pane, the
                // same as clicking into its terminal. Registered before the
                // tab's own controls, from where the tab sat last frame, so
                // the picker and the X, registered after, still win their
                // clicks: egui gives an overlap to the last-registered widget.
                let bar_id = ui.scope_id().with(("pane-tab", pane_index));
                let last_bar = ui.data(|data| data.get_temp::<eframe::egui::Rect>(bar_id));
                let click = ui.interact(
                    last_bar.unwrap_or(eframe::egui::Rect::NOTHING),
                    bar_id,
                    eframe::egui::Sense::click(),
                );
                let (pane_tab, requests) = pane_tab(
                    ui,
                    PaneTabInput {
                        pane_index,
                        pane_title: &pane_title,
                        chrome,
                        is_split,
                        pickable,
                        tab_broadcast,
                        has_slot: slot.is_some(),
                        broadcast_excluded: cell.broadcast_excluded,
                        pane_count,
                        maximize_active,
                    },
                );
                for request in requests {
                    match request {
                        PaneTabRequest::Bind(tab_index) => {
                            bind_request = Some((pane_index, tab_index));
                        }
                        PaneTabRequest::Spawn => spawn_request = Some(pane_index),
                        PaneTabRequest::Exclude(excluded) => {
                            exclude_request = Some((pane_index, excluded));
                        }
                        PaneTabRequest::Maximize => maximize_request = Some(pane_index),
                        PaneTabRequest::Unbind => unbind_request = Some(pane_index),
                        PaneTabRequest::Close => close_pane_request = Some(pane_index),
                    }
                }
                ui.data_mut(|data| data.insert_temp(bar_id, pane_tab.rect));
                if click.clicked() {
                    clicked_pane = Some(pane_index);
                    // And take the keyboard back, exactly as clicking into
                    // the terminal does. egui hands focus to a clicked
                    // widget, and `show_terminal` only re-requests it when
                    // *nothing* holds it — so without this the tab would
                    // keep focus and the shell would go deaf.
                    let keyboard = terminal_keyboard_id();
                    ui.ctx().memory_mut(|memory| memory.request_focus(keyboard));
                }
            }
            // The terminal's own area starts under the pane tab, and is
            // what the border frames.
            let term_rect = ui.available_rect_before_wrap();
            // Fetched here rather than passed in: the caller iterates a copied
            // list of slots so it never holds the tab across the draw, and one
            // entry at a time never aliases another.
            let Some(terminal) = slot.and_then(|id| store.get_mut(id)) else {
                // A blank pane: it still occupies its cell and still wears
                // the border, so the layout reads as a grid with an empty
                // slot rather than as a missing pane.
                //
                // Claiming the rect is load-bearing, not decoration. The
                // enclosing `allocate_ui_with_layout` advances the parent
                // by the child's *min_rect*, so a pane that only painted
                // would advance by the height of its own tab and let the
                // next pane eat the rest of the cell.
                let claimed = ui.allocate_rect(term_rect, eframe::egui::Sense::click());
                ui.painter().rect_filled(term_rect, 0.0, theme.background);
                if pane_chrome {
                    ui.painter().rect_stroke(
                        term_rect.shrink(0.5),
                        0.0,
                        eframe::egui::Stroke::new(1.0_f32, border),
                        eframe::egui::StrokeKind::Middle,
                    );
                }
                // Say what the empty cell is for. Without it a fresh split is
                // a screen of identical dark rectangles, and the one control
                // that fills them is an 11-point label on a pane tab.
                if is_split
                    && term_rect.height()
                        > 3.0 * ui.text_style_height(&eframe::egui::TextStyle::Small)
                {
                    // Wrapped to the pane and clipped to it: a narrow pane
                    // otherwise spilled the line into its neighbour.
                    let galley = ui.fonts_mut(|fonts| {
                        fonts.layout(
                            "Empty pane \u{2014} pick a session from the menu above".to_string(),
                            eframe::egui::FontId::proportional(12.0),
                            theme.foreground.gamma_multiply(0.45),
                            (term_rect.width() - 16.0).max(40.0),
                        )
                    });
                    ui.painter().with_clip_rect(term_rect).galley(
                        term_rect.center() - galley.size() / 2.0,
                        galley,
                        theme.foreground,
                    );
                }
                // Clickable so a blank pane can take focus, which is how
                // the picker will know which slot to bind.
                if claimed.clicked() {
                    clicked_pane = Some(pane_index);
                }
                return;
            };
            let pane_events: &[Event] = if is_active { &events } else { &[] };
            let pane_query = if is_active { query.as_str() } else { "" };
            // The page has no margin in the modern look, so the text keeps
            // one of its own, in the terminal's color.
            let mut text_ui = modern.map(|_| {
                ui.painter().rect_filled(term_rect, 0.0, theme.background);
                let mut inner = term_rect;
                inner.min += eframe::egui::vec2(4.0, 2.0);
                ui.advance_cursor_after_rect(term_rect);
                ui.new_child(eframe::egui::UiBuilder::new().max_rect(inner))
            });
            let PaneFrame {
                clicked,
                hovered,
                exit_status,
                wheel_zoom,
                link,
                mouse_paste,
                end_action,
                search,
            } = Self::render_terminal_pane(
                text_ui.as_mut().unwrap_or(ui),
                terminal,
                pane_events,
                pane_query,
                if is_active {
                    search_nav
                } else {
                    SearchNav::default()
                },
                theme,
                font.clone(),
                highlight,
                clipboard,
                (index, pane_index),
                selection,
                forwarded_press,
                bell_mode,
                reduce_motion,
            );
            if clicked {
                clicked_pane = Some(pane_index);
            }
            if is_active && search.is_some() {
                search_status = search;
            }
            if hovered {
                hovered_pane = Some(pane_index);
            }
            if let Some(status) = exit_status {
                exited.push(status);
            }
            if let Some(action) = end_action.filter(|_| is_active) {
                ended_pane = Some((pane_index, action));
            }
            if let Some(zoom) = wheel_zoom {
                font_wheel_zoom = Some(font_wheel_zoom.unwrap_or(1.0) * zoom);
            }
            if link.is_some() {
                follow_link = link;
            }
            if let (Some(text), Some(id)) = (mouse_paste, slot) {
                debug_focus(&format!(
                    "mouse paste into pane {pane_index} (clicked={clicked}, active={active})"
                ));
                mouse_pastes.push((id, text));
            }
            if pane_chrome {
                // Inset by half the stroke so the line lands on the pane's
                // own outermost pixels rather than straddling its
                // neighbour's.
                ui.painter().rect_stroke(
                    term_rect.shrink(0.5),
                    0.0,
                    eframe::egui::Stroke::new(1.0_f32, border),
                    eframe::egui::StrokeKind::Middle,
                );
            }
        };
        if tab.split_fractions.len() != pane_count {
            tab.split_fractions = equal_split_fractions(pane_count);
        }
        let fractions = tab.split_fractions.clone();
        let pane_ids = tab.panes.clone();
        let split_rect = ui.available_rect_before_wrap();
        let available = ui.available_size();
        // A grid reserves no room for dividers because it draws none: its
        // cells are equal by construction and there is no single axis for a
        // drag to redistribute.
        let divider_span = if is_single_axis(orientation) {
            PANE_DIVIDER_THICKNESS * pane_count.saturating_sub(1) as f32
        } else {
            0.0
        };
        // Divider drags are collected during layout and applied once the
        // pane borrow ends: (divider index, delta as a fraction of the
        // split axis).
        let mut divider_drag: Option<(usize, f32)> = None;
        let mut divider_reset = false;
        if maximize_active {
            // tmux-style zoom: the focused pane takes the whole tab area;
            // the split layout underneath is untouched and returns on
            // restore. Focus changes follow into the maximized view.
            if let Some(id) = pane_ids.get(active).copied() {
                render_pane(ui, active, id);
            }
        } else {
            match orientation {
                SplitOrientation::Columns => {
                    let content = (available.x - divider_span).max(1.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (pane_index, id) in pane_ids.iter().copied().enumerate() {
                            let width = fractions[pane_index] * content;
                            // Force a top-down layout inside each pane: the
                            // enclosing horizontal row would otherwise make
                            // the pane's terminal rows flow left-to-right.
                            ui.allocate_ui_with_layout(
                                eframe::egui::vec2(width, available.y),
                                eframe::egui::Layout::top_down(eframe::egui::Align::Min),
                                |ui| {
                                    render_pane(ui, pane_index, id);
                                },
                            );
                            if pane_index + 1 < pane_count {
                                let (drag, reset) = pane_divider(
                                    ui,
                                    eframe::egui::vec2(PANE_DIVIDER_THICKNESS, available.y),
                                    orientation,
                                    lock_dividers,
                                );
                                if let Some(delta) = drag {
                                    divider_drag = Some((pane_index, delta / content));
                                }
                                divider_reset |= reset;
                            }
                        }
                    });
                }
                SplitOrientation::Rows => {
                    let content = (available.y - divider_span).max(1.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (pane_index, id) in pane_ids.iter().copied().enumerate() {
                        let height = fractions[pane_index] * content;
                        // Match the horizontal arm and keep each pane's rows
                        // stacking top-down, independent of the parent layout.
                        ui.allocate_ui_with_layout(
                            eframe::egui::vec2(available.x, height),
                            eframe::egui::Layout::top_down(eframe::egui::Align::Min),
                            |ui| {
                                render_pane(ui, pane_index, id);
                            },
                        );
                        if pane_index + 1 < pane_count {
                            let (drag, reset) = pane_divider(
                                ui,
                                eframe::egui::vec2(available.x, PANE_DIVIDER_THICKNESS),
                                orientation,
                                lock_dividers,
                            );
                            if let Some(delta) = drag {
                                divider_drag = Some((pane_index, delta / content));
                            }
                            divider_reset |= reset;
                        }
                    }
                }
                SplitOrientation::Grid => {
                    // Row-major into `ceil(sqrt(n))` columns, and every cell
                    // of the shape is drawn whether or not a pane reaches it:
                    // three panes are a 2x2 whose fourth cell is blank. That
                    // blank is the feature's own example and it falls out of
                    // the shape rather than being handled.
                    //
                    // No dividers. A grid's cells are equal by construction
                    // and there is no single axis for a drag to redistribute,
                    // so `split_fractions` is untouched here and survives a
                    // cycle back to columns or rows unchanged.
                    let (rows, columns) = grid_dims(pane_count);
                    let cell =
                        eframe::egui::vec2(available.x / columns as f32, available.y / rows as f32);
                    ui.spacing_mut().item_spacing = eframe::egui::Vec2::ZERO;
                    for row_start in (0..grid_cells(pane_count)).step_by(columns) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = eframe::egui::Vec2::ZERO;
                            for cell_index in row_start..row_start + columns {
                                ui.allocate_ui_with_layout(
                                    cell,
                                    eframe::egui::Layout::top_down(eframe::egui::Align::Min),
                                    |ui| match pane_ids.get(cell_index).copied() {
                                        Some(slot) => render_pane(ui, cell_index, slot),
                                        // Past the last pane. This is filler,
                                        // not a blank *pane*: there is nothing
                                        // to bind a terminal to and nothing to
                                        // focus, so it wears the pane's
                                        // background and border and takes no
                                        // interaction at all. Drawing it is
                                        // what keeps the rows rectangular.
                                        None => {
                                            let rect = ui.available_rect_before_wrap();
                                            ui.allocate_rect(rect, eframe::egui::Sense::hover());
                                            ui.painter().rect_filled(rect, 0.0, theme.background);
                                            ui.painter().rect_stroke(
                                                rect.shrink(0.5),
                                                0.0,
                                                eframe::egui::Stroke::new(
                                                    1.0_f32,
                                                    inactive_tab_fill(ui.visuals(), None),
                                                ),
                                                eframe::egui::StrokeKind::Middle,
                                            );
                                        }
                                    },
                                );
                            }
                        });
                    }
                }
            }
        }
        // A broadcast is the one state where a keystroke does something other
        // than what the focused pane suggests, so the layout itself says so:
        // an amber frame around the whole split, in the same color the
        // toolbar's target count wears. A checkbox that scrolled out of a
        // narrow toolbar would otherwise be the only thing on screen saying
        // that every pane is listening.
        if tab_broadcast {
            ui.painter().rect_stroke(
                split_rect.shrink(1.0),
                2.0,
                eframe::egui::Stroke::new(2.0_f32, BROADCAST_WARNING_COLOR),
                eframe::egui::StrokeKind::Middle,
            );
        }
        if divider_reset {
            tab.split_fractions = equal_split_fractions(pane_count);
        } else if let Some((divider, delta)) = divider_drag {
            tab.split_fractions = dragged_split_fractions(&tab.split_fractions, divider, delta);
        }
        if let Some(pane) = clicked_pane {
            debug_focus(&format!(
                "pane {pane} takes focus (was {})",
                tab.active_pane
            ));
            tab.active_pane = pane;
        }
        self.terminal_view.search_status = search_status;
        if let Some((current, _)) = search_status {
            self.terminal_view.search_current = Some(current);
        }
        // The pane itself now says the session stopped and what to do next,
        // so this is a status line rather than an error.
        for status in exited {
            self.model.status = status;
        }
        if let Some((pane, action)) = ended_pane {
            self.dialogs.pending_end_action = Some((index, pane, action));
            ui.ctx().request_repaint();
        }
        if let Some(zoom) = font_wheel_zoom {
            if !lock_font_zoom
                && apply_terminal_font_wheel_zoom(&mut self.prefs, tab_profile.as_deref(), zoom)
            {
                self.persistence.prefs_save_deadline =
                    Some(gesture_prefs_save_deadline(std::time::Instant::now()));
                ui.ctx().request_repaint_after(GESTURE_PREFS_SAVE_DELAY);
            }
        }
        for (id, text) in mouse_pastes {
            self.paste_into(vec![id], text);
        }
        if let Some(url) = follow_link {
            if self.prefs.warn_before_following_links {
                // Defer to the confirmation dialog rendered later this frame.
                self.dialogs.pending_link = Some(url);
                self.dialogs.link_dialog_dont_ask = false;
            } else {
                ui.ctx().open_url(eframe::egui::OpenUrl::same_tab(url));
            }
        }
        // Binding and unbinding move a terminal between the strip and a pane,
        // which adds or removes a tab — so they happen here, after every
        // borrow of the tab list has ended.
        if let Some((pane, excluded)) = exclude_request {
            if let Some(pane) = self
                .terminal_tabs
                .get_mut(index)
                .and_then(|tab| tab.panes.get_mut(pane))
            {
                pane.broadcast_excluded = excluded;
            }
        }
        if let Some(pane) = maximize_request {
            if let Some(tab) = self.terminal_tabs.get_mut(index) {
                // Zoom the pane the menu was opened on, not whichever pane
                // happened to hold focus: the user pointed at one.
                tab.active_pane = pane;
                tab.maximized = !tab.maximized;
            }
        }
        if let Some(pane) = unbind_request {
            self.unbind_pane(index, pane);
        }
        if let Some((pane, from)) = bind_request {
            self.bind_pane(index, pane, from);
        }
        if let Some(pane) = spawn_request {
            self.open_local_terminal_in_pane(index, pane);
        }
        if let Some(pane) = close_pane_request {
            self.close_pane_session(index, pane);
        }
        hovered_pane
    }

    /// This frame's input for terminal tab `index`: the keyboard claimed for
    /// the terminal, clipboard chords rewritten, pastes checked, and input
    /// mirrored to broadcast targets (in which case none is left for the tab
    /// itself). Also asks a session shell for its folder after Enter.
    pub(super) fn take_terminal_input(
        &mut self,
        ui: &mut eframe::egui::Ui,
        index: usize,
    ) -> Vec<eframe::egui::Event> {
        use eframe::egui::Event;
        // The terminal owns the keyboard while it is the active view.
        //
        // It has to *hold egui focus* to do that, not merely wait for nobody
        // else to have it. egui reads Tab and the arrow keys as focus movement,
        // so pressing Tab in a shell used to park focus on some button — and
        // because this pane only read input while nothing was focused, the
        // terminal then went deaf to every subsequent keystroke, not just to
        // the Tab. Claiming focus with a filter that keeps those keys makes
        // Tab reach the shell as a completion, and arrows reach vim.
        //
        // Clicking a text field still moves focus there, which is what silences
        // the pane while the user types into it.
        //
        // The claim has to be staked on a *real widget*, and that is not a
        // detail: focusing a bare `Id` aborted the process. egui builds an
        // AccessKit node only for ids that pass through `create_widget` with a
        // focusable `Sense`, but it reports `memory.focused()` as the focused
        // node unconditionally, and its dead-man's switch for a vanished
        // focused widget deliberately skips the frame focus was gained. So a
        // synthetic id reached AccessKit as a tree whose focus was not in it,
        // `accesskit_consumer` asserted on exactly that inside
        // `accesskit_unix`'s `Adapter::update` while it held the write guard on
        // its tree, poisoning that lock — and the unwind then ran the adapter's
        // own `Drop`, which read-locks the same lock and panicked on the
        // poison. A panic in a destructor while unwinding is not recoverable:
        // the process aborts. It only happened on a desktop with an
        // accessibility bus, because `accesskit_unix` declines to start without
        // one, which is why no headless test here could have caught it.
        //
        // `focusable_noninteractive` is the sense that fixes it: it registers
        // the widget — and so the node — while sensing no pointer input, so
        // this rect cannot swallow a click from the panes and toolbars drawn
        // over it.
        let keyboard_widget = ui.interact(
            ui.available_rect_before_wrap(),
            terminal_keyboard_id(),
            eframe::egui::Sense::focusable_noninteractive(),
        );
        keyboard_widget.widget_info(|| {
            eframe::egui::WidgetInfo::labeled(
                eframe::egui::Role::Unknown,
                ui.is_enabled(),
                TERMINAL_KEYBOARD_ACCESSIBLE_NAME,
            )
        });
        let keyboard = keyboard_widget.id;
        // Focus coming back this frame means something else just let it go,
        // and when that was a text field Escape closed, the same Escape is in
        // this frame's input and must not reach the shell as well.
        let reclaimed = ui.ctx().memory(|memory| memory.focused()).is_none();
        if reclaimed {
            // Requested through the response rather than by id. It is the same
            // call underneath, but it cannot be written without a widget to
            // hang it on — which is the invariant this whole block exists to
            // keep.
            keyboard_widget.request_focus();
        }
        ui.ctx().memory_mut(|memory| {
            memory.set_focus_lock_filter(
                keyboard,
                eframe::egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            );
        });
        let focus = ui.ctx().memory(|memory| memory.focused());
        let events: Vec<Event> = if focus.is_some_and(|id| id != keyboard) {
            Vec::new()
        } else {
            // Rewrite the clipboard chords egui-winit swallowed back into the
            // keys a terminal expects, so the chord the user did not bind to
            // the clipboard still reaches the shell as its control byte.
            let bindings = self.prefs.clipboard_bindings();
            let events =
                ui.input(|input| terminal_input_events(&input.events, input.modifiers, bindings));
            // Menus, context menus and dropdowns are egui's foreground layers,
            // and pop-over windows its middle ones; this app puts nothing else
            // in either. Escape closes any of them, so while one is up it is
            // not the shell's.
            let menu_open = ui.ctx().memory(|memory| {
                memory.areas().visible_layer_ids().iter().any(|layer| {
                    matches!(
                        layer.order,
                        eframe::egui::Order::Foreground | eframe::egui::Order::Middle
                    )
                })
            });
            fold_alt_chords(without_dismissing_escape(events, menu_open || reclaimed))
        };
        // Enter may have changed directory. A session shell that does not say
        // so through OSC 7 gets its directory read for it shortly after, when
        // something wants to know: the pane following it, or a pane waiting to
        // connect where the shell is. Otherwise the terminal-folder button
        // asks when it is pressed.
        let entered = events.iter().any(|event| {
            matches!(
                event,
                Event::Key {
                    key: eframe::egui::Key::Enter,
                    pressed: true,
                    ..
                }
            )
        });
        let wants_cwd = self.prefs.sftp_auto_follow
            || (self.prefs.sftp_pane_on_connect
                && self.transfers.browser.browser_session().is_none());
        if entered && wants_cwd {
            let active = self
                .terminal_tabs
                .get(index)
                .and_then(|tab| tab.panes.get(tab.active_pane_index()))
                .and_then(|pane| pane.bound);
            if let Some(id) = active {
                if matches!(
                    self.terminals.origin(id),
                    Some(crate::workspace_state::TabOrigin::Session { .. })
                ) {
                    self.cwd
                        .probes
                        .command_entered(id, std::time::Instant::now());
                }
            }
        }
        // Pastes leave the stream here, so one that could run lines or hide
        // characters can wait for the user; they go where typing would.
        let (pastes, events): (Vec<Event>, Vec<Event>) = events
            .into_iter()
            .partition(|event| matches!(event, Event::Paste(_)));
        if !pastes.is_empty() {
            let mut targets = self.broadcast_targets_of(index);
            if targets.is_empty() {
                targets.extend(
                    self.terminal_tabs
                        .get(index)
                        .and_then(|tab| tab.panes.get(tab.active_pane_index()))
                        .and_then(|pane| pane.bound),
                );
            }
            for paste in pastes {
                if let Event::Paste(text) = paste {
                    self.paste_into(targets.clone(), text);
                }
            }
        }

        // Broadcast mode: mirror this frame's input to every included pane
        // in every tab, then hand the focused pane an empty slice so it does
        // not receive the input twice.
        let targets = if events.is_empty() {
            Vec::new()
        } else {
            self.broadcast_targets_of(index)
        };
        let broadcast_active = !targets.is_empty();
        for id in targets {
            if let Some(terminal) = self.terminals.get_mut(id) {
                forward_events(terminal, &events);
            }
        }
        let events: Vec<Event> = if broadcast_active { Vec::new() } else { events };
        events
    }

    /// The session accent color for one pane of tab `index`. `None` for a
    /// local shell or an uncolored session, which is what the tab fills fall
    /// back on.
    pub(super) fn pane_accent_color(&self, index: usize, pane: usize) -> Option<[u8; 3]> {
        let tab = self.terminal_tabs.get(index)?;
        let name = match self.terminals.origin(tab.panes.get(pane)?.bound?)? {
            crate::workspace_state::TabOrigin::Session { name }
            | crate::workspace_state::TabOrigin::Sftp { name } => name.as_str(),
            crate::workspace_state::TabOrigin::Local { .. } => return None,
        };
        effective_session_color(
            self.model.session_own_color(name),
            self.model.session_folder(name).as_deref(),
            &self.prefs.group_colors,
        )
    }

    /// Every pane's accent color for tab `index`, in pane order. Read before
    /// the tab list is borrowed mutably for drawing.
    pub(super) fn pane_accent_colors(&self, index: usize) -> Vec<Option<[u8; 3]>> {
        let Some(tab) = self.terminal_tabs.get(index) else {
            return Vec::new();
        };
        (0..tab.panes.len())
            .map(|pane| self.pane_accent_color(index, pane))
            .collect()
    }

    /// The session accent color the tab strip paints for tab `index`, taken
    /// from its active pane's origin.
    pub(super) fn tab_accent_color(&self, index: usize) -> Option<[u8; 3]> {
        let tab = self.terminal_tabs.get(index)?;
        self.pane_accent_color(index, tab.active_pane_index())
    }

    /// The saved-session name backing the active terminal tab, if that tab is
    /// a remote (SSH/SFTP) session rather than a local shell.
    /// The active pane's own origin, or `None` when the active tab is not a
    /// terminal.
    pub(super) fn active_pane_origin(&self) -> Option<&crate::workspace_state::TabOrigin> {
        let TabView::Terminal(index) = self.active_tab else {
            return None;
        };
        let tab = self.terminal_tabs.get(index)?;
        self.terminals.origin(tab.active_terminal()?)
    }

    /// The terminal in the active tab's focused pane, if any.
    pub(super) fn active_pane_terminal(&self) -> Option<&EmbeddedTerminal> {
        let TabView::Terminal(index) = self.active_tab else {
            return None;
        };
        let tab = self.terminal_tabs.get(index)?;
        self.terminals.get(tab.active_terminal()?)
    }

    /// Workstation-style bottom status bar for the active pane's host: the
    /// endpoint plus the configured metrics. Right-clicking the bar toggles
    /// which metrics show, persisted.
    ///
    /// Shown for a **local** terminal as well as a remote session. It was
    /// remote-only, and not for a stated reason — the collector was written
    /// around `ssh` and the local case was never wired, so a local shell got
    /// no bar at all even though its metrics are the cheaper ones to gather.
    /// Whether the host stats bar is drawn: it is on, and a terminal shows.
    pub(super) fn host_stats_shown(&self) -> bool {
        self.prefs.host_stats.enabled && matches!(self.active_tab, TabView::Terminal(_))
    }

    pub(super) fn show_host_stats_bar(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{self, RichText};
        use egui_phosphor::regular as ph;

        if !self.prefs.host_stats.enabled {
            return;
        }
        let ctx = &ui.ctx().clone();
        // Cloned out before the mutable borrows below: the plan names a
        // session by value, and the auth method has to be read while the
        // model is still borrowed immutably.
        let origin = self.active_pane_origin().cloned();
        let auth = origin
            .as_ref()
            .and_then(|origin| match origin {
                crate::workspace_state::TabOrigin::Session { name }
                | crate::workspace_state::TabOrigin::Sftp { name } => Some(name.clone()),
                crate::workspace_state::TabOrigin::Local { .. } => None,
            })
            .and_then(|session| self.model.session_profile(&session))
            .map(|profile| profile.auth_method);
        let session_live = self
            .active_pane_terminal()
            .is_some_and(|terminal| !terminal.has_ended());
        let plan = crate::host_stats::stats_plan(origin.as_ref(), auth, session_live)
            // This machine's numbers come from `/proc`. A server's are asked
            // for on the server, so they are there on every system.
            .filter(|plan| {
                cfg!(target_os = "linux") || plan.target != crate::host_stats::StatsTarget::Local
            });
        let Some(plan) = plan else {
            // Not a terminal tab: Home and the SFTP workspace have their own
            // status line and no host to report on.
            self.host_stats_poller = None;
            return;
        };

        // The label the bar leads with, and the fallback for the `host` metric
        // until the first sample names the machine itself.
        let (icon, title, endpoint) = match &plan.target {
            crate::host_stats::StatsTarget::Local => (
                ph::DESKTOP_TOWER,
                LOCAL_HOST_STATS_TITLE.to_string(),
                LOCAL_HOST_STATS_TITLE.to_string(),
            ),
            crate::host_stats::StatsTarget::Remote(session) if !session_live => (
                ph::LINK_BREAK,
                format!("{session} \u{00b7} disconnected"),
                self.model
                    .session_endpoint(session)
                    .unwrap_or_else(|| session.clone()),
            ),
            crate::host_stats::StatsTarget::Remote(session) => (
                ph::PLUGS_CONNECTED,
                session.clone(),
                self.model
                    .session_endpoint(session)
                    .unwrap_or_else(|| session.clone()),
            ),
        };

        // Keep a background poller running for the active target, restarting
        // it only when the target itself changes.
        if plan.pollable {
            let restart = self
                .host_stats_poller
                .as_ref()
                .is_none_or(|poller| *poller.target() != plan.target);
            if restart {
                self.host_stats_poller = match &plan.target {
                    crate::host_stats::StatsTarget::Local => Some(
                        crate::host_stats::HostStatsPoller::start_local(HOST_STATS_INTERVAL),
                    ),
                    crate::host_stats::StatsTarget::Remote(session) => self
                        .model
                        .session_profile(session)
                        .and_then(|profile| {
                            let control_path = self.model.control_path_for(&profile);
                            SshCommand::shared_client(&profile, control_path.as_deref()).ok()
                        })
                        .map(|command| {
                            crate::host_stats::HostStatsPoller::start(
                                session.clone(),
                                &command,
                                HOST_STATS_INTERVAL,
                            )
                        }),
                };
            }
        } else {
            self.host_stats_poller = None;
        }
        let stats = self
            .host_stats_poller
            .as_ref()
            .and_then(|poller| poller.latest());

        // Edit a copy so the render closure doesn't borrow `self`.
        let mut config = self.prefs.host_stats;
        let margin = egui::Margin {
            left: 10,
            right: 10,
            top: 2,
            bottom: 0,
        };
        let bar =
            bottom_bar(ui, "host-stats-bar").frame(line_within(bar_frame(ctx, margin), LINE_ABOVE));
        bar.show(ui, |ui| {
            if skin(ui.ctx()).is_some() {
                ui.spacing_mut().interact_size.y = app_status_bar::STATUS_ROW;
            }
            // One line, not wrapped: see controllers::host_stats_fit. Each
            // metric is laid out first, so its width is known before the
            // line is filled.
            let font = egui::TextStyle::Body.resolve(ui.style());
            let weak = ui.visuals().weak_text_color();
            let strong = ui.visuals().text_color();
            let metrics: Vec<(String, std::sync::Arc<egui::Galley>)> = config
                .entries()
                .into_iter()
                .filter(|(_, _, on)| *on)
                .map(|(metric, _, _)| {
                    let (name, value) = host_stat_display(metric, &endpoint, stats.as_ref());
                    // Name and value as one label: the line ends between
                    // metrics, never inside one.
                    let mut job = egui::text::LayoutJob::default();
                    job.append(
                        &format!("{name}  "),
                        0.0,
                        egui::TextFormat::simple(font.clone(), weak),
                    );
                    job.append(&value, 0.0, egui::TextFormat::simple(font.clone(), strong));
                    (
                        format!("{name} {value}"),
                        ui.fonts_mut(|fonts| fonts.layout_job(job)),
                    )
                })
                .collect();
            let title_text = format!("{icon} {title}");
            let title_width = ui
                .fonts_mut(|fonts| fonts.layout_no_wrap(title_text.clone(), font.clone(), strong))
                .size()
                .x;
            // A separator is its own spacing (egui draws it 6 points wide)
            // plus item spacing on both sides. Counted short, the last label
            // was clipped at the panel's edge ("+2 mo").
            let gap = 2.0 * ui.spacing().item_spacing.x + 6.0 + 1.0;
            let more_width = ui
                .fonts_mut(|fonts| fonts.layout_no_wrap("+99 more".into(), font.clone(), weak))
                .size()
                .x;
            let widths: Vec<f32> = metrics.iter().map(|(_, galley)| galley.size().x).collect();
            let shown = crate::controllers::host_stats_fit::metrics_that_fit(
                title_width,
                &widths,
                gap,
                more_width,
                ui.available_width(),
            );
            let response = ui
                .horizontal(|ui| {
                    ui.label(RichText::new(&title_text).strong());
                    for (_, galley) in &metrics[..shown] {
                        ui.separator();
                        ui.add(egui::Label::new(galley.clone()).extend());
                    }
                    if let Some(more) =
                        crate::controllers::host_stats_fit::more_label(metrics.len() - shown)
                    {
                        ui.separator();
                        let hidden: Vec<&str> = metrics[shown..]
                            .iter()
                            .map(|(text, _)| text.as_str())
                            .collect();
                        ui.label(RichText::new(more).color(weak))
                            .on_hover_text(hidden.join("\n"));
                    }
                })
                .response;
            let response = response.on_hover_text("Right-click to choose which metrics to show");
            context_menu(&response, |ui| {
                checkbox(ui, &mut config.enabled, "Show host status bar");
                ui.separator();
                for (metric, label, on) in config.entries() {
                    let mut on = on;
                    if checkbox(ui, &mut on, label).changed() {
                        config.toggle(metric, on);
                    }
                }
            });
        });
        if config != self.prefs.host_stats {
            self.prefs.host_stats = config;
            let _ = self.prefs.save();
        }
    }
}

/// With `OPENXTERM_DEBUG_FOCUS` set, say on stderr how pane focus moved.
fn debug_focus(message: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("OPENXTERM_DEBUG_FOCUS").is_some()) {
        eprintln!("[focus] {message}");
    }
}
