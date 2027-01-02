//! The toolbar under the menu bar: tab-strip controls and the active
//! terminal's copy, split, broadcast and snippet controls.

use super::*;

/// What the toolbar's controls asked for this frame. The menus borrow
/// `self` while they draw, so clicks are recorded here and applied after.
pub(super) struct ToolbarActions {
    pub(super) active_terminal_index: Option<usize>,
    pub(super) copy_screen: bool,
    pub(super) copy_selection: bool,
    pub(super) preset_requested: Option<PresetRequest>,
    pub(super) add_pane: bool,
    pub(super) remove_pane: bool,
    pub(super) toggle_broadcast: bool,
    pub(super) set_all_excluded: Option<bool>,
    pub(super) set_pane_excluded: Option<(usize, bool)>,
    pub(super) broadcast_paste: Option<String>,
    pub(super) clear_scrollback_clicked: bool,
    pub(super) prefs_dirty: bool,
    pub(super) send_snippet: Option<String>,
}

/// A toolbar button's face: its icon, and its name while there is room. An
/// icon alone is larger in the modern look, where nothing frames it.
fn toolbar_face(
    ctx: &eframe::egui::Context,
    icon: &str,
    label: &str,
    show_label: bool,
) -> eframe::egui::RichText {
    let face = eframe::egui::RichText::new(toolbar_button_text(icon, label, show_label));
    if skin(ctx).is_some() && !show_label {
        face.size(TOOLBAR_ICON)
    } else {
        face
    }
}

/// The face of the buttons that add a pane to a split and take one away.
fn pane_count_face(ctx: &eframe::egui::Context, sign: &str) -> eframe::egui::RichText {
    use egui_phosphor::regular as ph;

    match skin(ctx) {
        Some(_) => {
            let icon = if sign == "+" { ph::PLUS } else { ph::MINUS };
            eframe::egui::RichText::new(icon).size(TOOLBAR_ICON)
        }
        None => eframe::egui::RichText::new(sign),
    }
}

/// `text`, strong in the Legacy Look. A modern [`checkbox`] sets the strong
/// color for its own check mark, so its label must not use it.
fn strong_in_legacy(
    ctx: &eframe::egui::Context,
    text: eframe::egui::RichText,
) -> eframe::egui::RichText {
    if skin(ctx).is_some() {
        text
    } else {
        text.strong()
    }
}

/// The size of a toolbar icon that stands alone, in the modern look.
const TOOLBAR_ICON: f32 = 16.0;

/// How high the list of terminal schemes in the Options menu gets before it
/// scrolls.
const SCHEME_MENU_HEIGHT: f32 = 260.0;

impl NativeWorkstationApp {
    /// Draw the toolbar, then apply what was clicked.
    pub(super) fn show_toolbar(
        &mut self,
        ui: &mut eframe::egui::Ui,
        gradients: bool,
        toolbar_height: f32,
    ) {
        let actions = self.draw_toolbar(ui, gradients, toolbar_height);
        self.apply_toolbar(ui.ctx(), actions);
    }

    /// Draw the toolbar and record what its controls asked for.
    pub(super) fn draw_toolbar(
        &mut self,
        ui: &mut eframe::egui::Ui,
        gradients: bool,
        toolbar_height: f32,
    ) -> ToolbarActions {
        use eframe::egui::{self, RichText};
        let ctx = &ui.ctx().clone();
        // The terminal's own controls live in this toolbar rather than in a
        // strip above the panes, so the terminal reaches the tab strip with
        // nothing between them. Clicks are recorded here and applied once the
        // panel closes: the menus already borrow `self` while they draw.
        let active_terminal_index = match self.active_tab {
            TabView::Terminal(index) if index < self.terminal_tabs.len() => Some(index),
            _ => None,
        };
        let active_tab_ref = active_terminal_index.and_then(|index| self.terminal_tabs.get(index));
        let active_pane_count = active_tab_ref.map_or(0, |tab| tab.panes.len());
        let active_split_orientation = active_tab_ref
            .filter(|tab| tab.is_split)
            .map(|tab| tab.orientation);
        let active_broadcast = active_tab_ref.is_some_and(|tab| tab.broadcast);
        // Copied out because the Targets menu draws while `self` is borrowed
        // by the panel, and the store is read inside it for each pane's title.
        let active_slots: Vec<(Option<TerminalId>, bool)> = active_tab_ref
            .map(|tab| tab.panes.iter().map(Pane::broadcast_slot).collect())
            .unwrap_or_default();
        let mut copy_screen = false;
        let mut copy_selection = false;
        let mut preset_requested: Option<PresetRequest> = None;
        let mut add_pane = false;
        let mut remove_pane = false;
        let mut toggle_broadcast = false;
        let mut set_all_excluded: Option<bool> = None;
        let mut set_pane_excluded: Option<(usize, bool)> = None;
        let mut broadcast_paste: Option<String> = None;
        let mut clear_scrollback_clicked = false;
        let mut prefs_dirty = false;
        let mut send_snippet: Option<String> = None;
        egui::Panel::top("toolbar")
            .min_size(toolbar_height)
            .frame(line_within(
                bar_frame(ctx, egui::Margin::symmetric(6, 1)),
                LINE_BELOW,
            ))
            .show(ui, |ui| {
                Self::paint_surface(ui, gradients);
                quiet_controls(ui);
                if skin(ctx).is_some() {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().button_padding = egui::vec2(7.0, 2.0);
                }
                let labels = toolbar_labels(
                    ui.available_width(),
                    toolbar_extra_width(active_split_orientation.is_some(), active_broadcast),
                );
                responsive_toolbar(ui, |ui| {
                    // The name goes first when room is short: the window's
                    // title already says it, and at icons-only it was the
                    // widest thing on a row that wrapped.
                    // The modern look leaves the name to the title altogether.
                    if labels.ribbon_labels() && skin(ctx).is_none() {
                        ui.heading(RichText::new(crate::APP_NAME).strong());
                        ui.separator();
                    }
                    // Workstation-style function ribbon: a Phosphor icon plus a
                    // label per function. Each opens its workspace or action;
                    // the icons pair with the activity-rail modes.
                    use egui_phosphor::regular as ph;
                    // The ribbon is the most-looked-at row of buttons in the
                    // app, so it gets the raised treatment first.
                    // Icons pair positionally with RIBBON, which is the
                    // ordered table of what the ribbon offers.
                    const RIBBON_ICONS: [&str; 6] = [
                        ph::DESKTOP_TOWER,
                        ph::TERMINAL_WINDOW,
                        ph::FOLDER_OPEN,
                        ph::TOOLBOX,
                        ph::PLUGS_CONNECTED,
                        ph::GEAR_SIX,
                    ];
                    let mut clicked_ribbon = None;
                    for (icon, (label, hover, action)) in RIBBON_ICONS.iter().zip(RIBBON) {
                        let button = egui::Button::new(toolbar_face(
                            ctx,
                            icon,
                            label,
                            labels.ribbon_labels(),
                        ));
                        let hover = if labels.ribbon_labels() {
                            hover.to_string()
                        } else {
                            format!("{label}: {hover}")
                        };
                        let response = shiny_button(ui, button, gradients).on_hover_text(hover);
                        accessible_name(&response, label);
                        if response.clicked() {
                            clicked_ribbon = Some(action);
                        }
                    }
                    match clicked_ribbon {
                        Some(RibbonAction::SessionWizard) => self.open_session_wizard(),
                        Some(RibbonAction::LocalTerminal) => self.open_local_terminal(),
                        Some(RibbonAction::SftpWindow) => self.open_sftp_workspace_tab(),
                        Some(RibbonAction::Section(section)) => self.open_section(section),
                        None => {}
                    }
                    ui.separator();
                    // One dropdown, three shapes: the
                    // terminal showing moves into the first pane and the rest
                    // start local shells. On a split tab the same pick
                    // reshapes it, never dropping a pane; + and − beside it
                    // add and remove panes in that shape.
                    //
                    // Outside the "needs an active terminal" group below: a
                    // layout opens with or without a terminal to carry.
                    let split = menu_button(
                        ui,
                        toolbar_face(
                            ctx,
                            ph::SQUARE_SPLIT_HORIZONTAL,
                            "Split",
                            labels.secondary_labels(),
                        ),
                        |ui| {
                            for (label, preset) in crate::controllers::split_layout::SPLIT_PRESETS {
                                let icon = match preset.orientation {
                                    SplitOrientation::Columns => ph::SQUARE_SPLIT_HORIZONTAL,
                                    SplitOrientation::Rows => ph::SQUARE_SPLIT_VERTICAL,
                                    SplitOrientation::Grid => ph::GRID_FOUR,
                                };
                                if ui.button(format!("{icon}  {label}")).clicked() {
                                    preset_requested = Some(PresetRequest::Layout(preset));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui
                                .button("Empty layout")
                                .on_hover_text("Blank panes, to fill with sessions one by one")
                                .clicked()
                            {
                                preset_requested = Some(PresetRequest::Empty);
                                ui.close();
                            }
                        },
                    )
                    .response
                    .on_hover_text(
                        "Split: vertical (Ctrl+Shift+D), horizontal (Ctrl+Shift+E) or grid",
                    );
                    accessible_name(&split, "Split");
                    // Only while a split tab is showing, because they act on
                    // that tab.
                    if let Some(current) = active_split_orientation {
                        let grown = pane_count_after_add(current, active_pane_count);
                        let add = ui
                            .add_enabled(
                                can_add_pane_in(current, active_pane_count),
                                egui::Button::new(pane_count_face(ctx, "+")),
                            )
                            .on_hover_text(format!(
                                "{active_pane_count} panes — click for {grown}, up to \
                                 {MAX_SPLIT_PANES}"
                            ));
                        accessible_name(&add, "Add a pane");
                        if add.clicked() {
                            add_pane = true;
                        }
                        let shrunk = pane_count_after_remove(current, active_pane_count);
                        let remove = ui
                            .add_enabled(
                                can_remove_pane_in(current, active_pane_count),
                                egui::Button::new(pane_count_face(ctx, "\u{2212}")),
                            )
                            .on_hover_text(format!(
                                "{active_pane_count} panes — click for {shrunk}; whatever the \
                                 dropped panes show goes back to being a tab"
                            ));
                        accessible_name(&remove, "Remove a pane");
                        if remove.clicked() {
                            remove_pane = true;
                        }
                        // Broadcast sits with Split because the two are used
                        // together: a broadcast *is* a split tab with the
                        // sessions bound into it, so the control that turns it
                        // on belongs beside the control that makes the layout.
                        //
                        // A checkbox rather than a toggling icon button. It is
                        // a mode with consequences — every keystroke goes to
                        // every bound pane — and a mode that is on needs to say
                        // so from across the room, which a pressed-looking icon
                        // does not.
                        ui.add_space(4.0);
                        let mut broadcast_on = active_broadcast;
                        let broadcast = checkbox(
                            ui,
                            &mut broadcast_on,
                            // Its name goes with the other labels when the
                            // toolbar is down to icons; when broadcast is
                            // on, the warning beside it still says so.
                            strong_in_legacy(
                                ctx,
                                toolbar_face(
                                    ctx,
                                    ph::BROADCAST,
                                    "Enable Broadcast",
                                    labels.ribbon_labels(),
                                ),
                            ),
                        )
                        .on_hover_text("Send typed input to every bound pane of this split");
                        broadcast.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::Checkbox,
                                true,
                                broadcast_on,
                                "Enable Broadcast",
                            )
                        });
                        if broadcast.changed() {
                            toggle_broadcast = true;
                        }
                        if active_broadcast {
                            let (included, total) = broadcast_counts(active_slots.iter().copied());
                            ui.colored_label(
                                BROADCAST_WARNING_COLOR,
                                format!("{} {}", ph::WARNING, broadcast_summary(included, total)),
                            );
                            // This tab's panes, in the order they are drawn.
                            // The label says which pane rather than which
                            // terminal, because the exclusion is a property of
                            // the slot.
                            menu_button(ui, format!("{} Targets", ph::LIST_CHECKS), |ui| {
                                ui.horizontal(|ui| {
                                    if ui.button("Include all").clicked() {
                                        set_all_excluded = Some(false);
                                    }
                                    if ui.button("Exclude all").clicked() {
                                        set_all_excluded = Some(true);
                                    }
                                });
                                ui.separator();
                                let mut any = false;
                                for (pane_index, (bound, excluded)) in
                                    active_slots.iter().copied().enumerate()
                                {
                                    let Some(id) = bound else {
                                        continue;
                                    };
                                    any = true;
                                    let title = self
                                        .terminals
                                        .get(id)
                                        .map_or_else(String::new, EmbeddedTerminal::display_title);
                                    let mut included = !excluded;
                                    let label = format!("Pane {} \u{b7} {title}", pane_index + 1);
                                    if checkbox(ui, &mut included, label).changed() {
                                        set_pane_excluded = Some((pane_index, !included));
                                    }
                                }
                                if !any {
                                    ui.label("No sessions bound into this split yet.");
                                }
                            })
                            .response
                            .on_hover_text("Choose which panes receive broadcast input");
                            if ui
                                .button(format!("{} Paste", ph::CLIPBOARD_TEXT))
                                .on_hover_text("Paste the clipboard into every included pane")
                                .clicked()
                            {
                                if let Some(text) = Self::clipboard_text() {
                                    broadcast_paste = Some(text);
                                }
                            }
                        }
                    }
                    // Workstation-style quick actions for the active terminal:
                    // everything the pane strip used to carry.
                    ui.add_enabled_ui(active_terminal_index.is_some(), |ui| {
                        // Not on a split tab. Copy screen, Maximize and Close
                        // pane are all "the focused pane", and a split is the
                        // one place where which pane that is has to be worked
                        // out from the layout rather than read off the strip —
                        // so each one asked the user to keep the focus in their
                        // head while the row of buttons said nothing about it.
                        // Their homes now: Copy screen is a session tab's
                        // button; Maximize and Close pane live on the pane
                        // itself, in the menu on its own tab, next to the
                        // pane they act on. Ctrl+Shift+Z still zooms.
                        if active_split_orientation.is_none() {
                            let copy = ui
                                .button(toolbar_face(
                                    ctx,
                                    ph::COPY,
                                    "Copy screen",
                                    labels.secondary_labels(),
                                ))
                                .on_hover_text("Copy the focused pane's visible screen");
                            accessible_name(&copy, "Copy screen");
                            if copy.clicked() {
                                copy_screen = true;
                            }
                        }
                        let options = menu_button(
                            ui,
                            toolbar_face(
                                ctx,
                                ph::SLIDERS_HORIZONTAL,
                                "Options",
                                labels.secondary_labels(),
                            ),
                            |ui| {
                                ui.label("Color scheme");
                                let own: Vec<crate::term_render::TermTheme> = self
                                    .prefs
                                    .custom_themes
                                    .iter()
                                    .map(crate::ui_prefs::CustomThemeConfig::to_theme)
                                    .collect();
                                let names = crate::term_render::available_themes(&own)
                                    .into_iter()
                                    .map(|theme| theme.name.to_string());
                                // More names than a small screen is high, and
                                // the options under them have to be in reach.
                                eframe::egui::ScrollArea::vertical()
                                    .max_height(SCHEME_MENU_HEIGHT)
                                    .show(ui, |ui| {
                                        for name in names {
                                            let selected = self.prefs.terminal_theme == name;
                                            if ui.selectable_label(selected, &name).clicked() {
                                                self.prefs.terminal_theme = name;
                                                prefs_dirty = true;
                                                ui.close();
                                            }
                                        }
                                    });
                                ui.separator();
                                if checkbox(
                                    ui,
                                    &mut self.prefs.copy_on_select,
                                    "Copy selection to clipboard",
                                )
                                .changed()
                                {
                                    prefs_dirty = true;
                                }
                                if checkbox(
                                    ui,
                                    &mut self.prefs.highlight_output,
                                    "Highlight URLs, IPs, and errors",
                                )
                                .changed()
                                {
                                    prefs_dirty = true;
                                }
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label("Font size");
                                    if ui.small_button("-").clicked() && self.prefs.font_size > 8.0
                                    {
                                        self.prefs.font_size -= 1.0;
                                        prefs_dirty = true;
                                    }
                                    ui.label(format!("{:.0}", self.prefs.font_size));
                                    if ui.small_button("+").clicked() && self.prefs.font_size < 32.0
                                    {
                                        self.prefs.font_size += 1.0;
                                        prefs_dirty = true;
                                    }
                                });
                                ui.separator();
                                if ui.button("Copy selection now").clicked() {
                                    copy_selection = true;
                                    ui.close();
                                }
                                if ui
                                    .button("Clear scrollback")
                                    .on_hover_text(
                                        "Drop the focused pane's history; the live screen stays",
                                    )
                                    .clicked()
                                {
                                    clear_scrollback_clicked = true;
                                    ui.close();
                                }
                            },
                        )
                        .response
                        .on_hover_text(
                            "Options: theme, selection and font settings for the terminal",
                        );
                        accessible_name(&options, "Terminal options");
                        let snippets = menu_button(
                            ui,
                            toolbar_face(ctx, ph::CODE, "Snippets", labels.secondary_labels()),
                            |ui| {
                                if self.prefs.snippets.is_empty() {
                                    ui.label("No snippets yet; add them in Settings.");
                                }
                                for snippet in &self.prefs.snippets {
                                    let label = if snippet.auto_run {
                                        format!("{} \u{23ce}", snippet.name)
                                    } else {
                                        snippet.name.clone()
                                    };
                                    if ui.button(label).on_hover_text(&snippet.command).clicked() {
                                        send_snippet = Some(snippet.name.clone());
                                        ui.close();
                                    }
                                }
                            },
                        )
                        .response
                        .on_hover_text(concat!(
                            "Snippets: send a saved command to the focused pane ",
                            "(or every pane while Broadcast is on)"
                        ));
                        accessible_name(&snippets, "Snippets");
                    });
                    ui.separator();
                    // A bare searchbar: no caption, and the "Search..." placeholder
                    // clears the moment the field takes focus.
                    ui.add_enabled_ui(active_terminal_index.is_some(), |ui| {
                        // A fixed id, not one derived from this `Ui`: the
                        // toolbar's widget count changes as Broadcast turns its
                        // extra controls on and off, and a derived id would move
                        // with it and drop the focus Ctrl+Shift+F just asked for.
                        let search_id = egui::Id::new("terminal-scrollback-search");
                        let search_focused = ui.memory(|mem| mem.has_focus(search_id));
                        let hint = if search_focused { "" } else { "Search..." };
                        let search = ui.add(
                            egui::TextEdit::singleline(&mut self.terminal_view.search)
                                .id(search_id)
                                .hint_text(hint)
                                .desired_width(if labels.secondary_labels() {
                                    180.0
                                } else if labels.ribbon_labels() {
                                    130.0
                                } else {
                                    // Icons only: the row is at its narrowest.
                                    90.0
                                }),
                        );
                        if std::mem::take(&mut self.terminal_view.focus_search) {
                            search.request_focus();
                        }
                        if search.changed() {
                            // A new query starts again at the newest match.
                            self.terminal_view.search_current = None;
                            self.terminal_view.search_jump = true;
                        }
                        // Enter steps to the previous (older) match and keeps
                        // the field focused; Shift+Enter, the next. F3 and
                        // Shift+F3 do the same from anywhere.
                        let shift = ui.input(|input| input.modifiers.shift);
                        let enter = search.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        let f3 = ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::NONE, egui::Key::F3)
                                || input.consume_key(egui::Modifiers::SHIFT, egui::Key::F3)
                        });
                        if !self.terminal_view.search.trim().is_empty() {
                            if enter || f3 {
                                self.terminal_view.search_step = Some(shift);
                            }
                            if enter {
                                search.request_focus();
                            }
                            let (current, count) =
                                self.terminal_view.search_status.unwrap_or((0, 0));
                            ui.label(crate::controllers::terminal_search::position_label(
                                current, count,
                            ));
                            if ui
                                .add_enabled(count > 0, egui::Button::new(ph::CARET_UP).small())
                                .on_hover_text("Previous match (Enter, F3)")
                                .clicked()
                            {
                                self.terminal_view.search_step = Some(false);
                            }
                            if ui
                                .add_enabled(count > 0, egui::Button::new(ph::CARET_DOWN).small())
                                .on_hover_text("Next match (Shift+Enter, Shift+F3)")
                                .clicked()
                            {
                                self.terminal_view.search_step = Some(true);
                            }
                        }
                        if !self.terminal_view.search.is_empty()
                            && ui.small_button("Clear").clicked()
                        {
                            self.terminal_view.search.clear();
                            self.terminal_view.search_current = None;
                            self.terminal_view.search_status = None;
                        }
                    });
                    ui.separator();
                    // Reflect the live fullscreen state: the button illuminates
                    // and switches to "Exit fullscreen" while active.
                    let is_fullscreen =
                        ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
                    let (fs_icon, fs_label) = if is_fullscreen {
                        (ph::ARROWS_IN, "Exit fullscreen")
                    } else {
                        (ph::ARROWS_OUT, "Fullscreen")
                    };
                    let fullscreen = ui
                        .selectable_label(
                            is_fullscreen,
                            toolbar_face(ctx, fs_icon, fs_label, labels.secondary_labels()),
                        )
                        .on_hover_text(format!("{fs_label} (F11)"));
                    accessible_name(&fullscreen, fs_label);
                    if fullscreen.clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_fullscreen));
                    }
                });
            });
        ToolbarActions {
            active_terminal_index,
            copy_screen,
            copy_selection,
            preset_requested,
            add_pane,
            remove_pane,
            toggle_broadcast,
            set_all_excluded,
            set_pane_excluded,
            broadcast_paste,
            clear_scrollback_clicked,
            prefs_dirty,
            send_snippet,
        }
    }

    /// Apply the toolbar's clicks now that the panel has released `self`.
    pub(super) fn apply_toolbar(&mut self, ctx: &eframe::egui::Context, actions: ToolbarActions) {
        let ToolbarActions {
            active_terminal_index,
            copy_screen,
            copy_selection,
            preset_requested,
            add_pane,
            remove_pane,
            toggle_broadcast,
            set_all_excluded,
            set_pane_excluded,
            broadcast_paste,
            clear_scrollback_clicked,
            prefs_dirty,
            send_snippet,
        } = actions;
        // Apply the toolbar's clicks now that the panel has released `self`.
        // Closing a pane is applied last, so the tab list it may shrink is
        // still intact for everything ahead of it — and because this runs
        // before the central panel, the pane it removed is never drawn.
        if prefs_dirty {
            let _ = self.prefs.save();
        }
        // Split needs no active terminal: it opens a layout.
        match preset_requested {
            Some(PresetRequest::Layout(preset)) => self.split_into_preset(preset),
            Some(PresetRequest::Empty) => {
                let orientation = split_direction_from_workspace(self.prefs.split_orientation);
                self.open_split_tab(orientation);
            }
            None => {}
        }
        if let Some(index) = active_terminal_index {
            if add_pane {
                self.add_split_pane(index);
            }
            if remove_pane {
                self.remove_split_pane(index);
            }
            if toggle_broadcast {
                self.toggle_split_broadcast(index);
            }
            if let Some(excluded) = set_all_excluded {
                if let Some(tab) = self.terminal_tabs.get_mut(index) {
                    for pane in &mut tab.panes {
                        pane.broadcast_excluded = excluded;
                    }
                }
            }
            if let Some((pane_index, excluded)) = set_pane_excluded {
                if let Some(pane) = self
                    .terminal_tabs
                    .get_mut(index)
                    .and_then(|tab| tab.panes.get_mut(pane_index))
                {
                    pane.broadcast_excluded = excluded;
                }
            }
            if let Some(text) = broadcast_paste {
                self.broadcast_paste_text(index, &text);
            }
        }
        if let Some(index) = active_terminal_index {
            if let Some(name) = send_snippet {
                self.send_snippet(index, &name);
            }
            if copy_screen {
                if let Some(terminal) = self
                    .terminal_tabs
                    .get(index)
                    .and_then(TerminalTab::active_terminal)
                    .and_then(|id| self.terminals.get(id))
                {
                    let text = terminal.lines().join("\n");
                    copy_text(ctx, text);
                }
            }
            if clear_scrollback_clicked {
                if let Some(terminal) = self
                    .terminal_tabs
                    .get(index)
                    .and_then(TerminalTab::active_terminal)
                    .and_then(|id| self.terminals.get_mut(id))
                {
                    terminal.clear_scrollback();
                }
            }
        }
        if copy_selection {
            if let Some(selection) = self.terminal_view.selection.filter(|s| !s.is_empty()) {
                if let Some(terminal) = self
                    .terminal_tabs
                    .get(selection.tab)
                    .and_then(|tab| tab.panes.get(selection.pane).and_then(|pane| pane.bound))
                    .and_then(|id| self.terminals.get(id))
                {
                    let (start, end) = selection.ordered();
                    copy_text(ctx, terminal.text_in_range(start, end));
                }
            }
        }
    }
}

/// A layout picked from the Split button's menu.
pub(super) enum PresetRequest {
    Layout(crate::controllers::split_layout::SplitPreset),
    Empty,
}
