//! eframe::App: the per-frame update loop.

use super::*;

/// The sidebar's margin in the modern look.
const SIDEBAR_MARGIN: eframe::egui::Margin = eframe::egui::Margin::symmetric(8, 8);

impl eframe::App for NativeWorkstationApp {
    /// Take Ctrl+Tab and Ctrl+Shift+Tab out of the input before egui sees it.
    ///
    /// egui moves keyboard focus on Tab whatever modifiers are held, so the
    /// tab-switching chord also walked focus along the menu bar (Terminal,
    /// Sessions, View, ...). Consuming the key during the frame is too late:
    /// focus has already moved by then.
    fn raw_input_hook(
        &mut self,
        ctx: &eframe::egui::Context,
        raw_input: &mut eframe::egui::RawInput,
    ) {
        if let Some(cycle) = take_tab_cycle_chord(&mut raw_input.events) {
            self.terminal_view.pending_tab_cycle = Some(cycle);
        }
        wrap_dialog_tab(ctx, &mut raw_input.events);
        press_pending_menu(ctx, &mut raw_input.events);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.release_for_exit();
    }

    fn ui(&mut self, ui: &mut eframe::egui::Ui, frame: &mut eframe::Frame) {
        use eframe::egui;

        // Panels are laid out in `ui`; everything else needs the context only.
        let ctx = &ui.ctx().clone();

        // SIGTERM, SIGHUP or SIGINT: quit as Quit does, without the question
        // (nobody is there to answer it), so the exit cleanup runs.
        if crate::quit_signals::requested() && !self.dialogs.quit_confirmed {
            self.dialogs.quit_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.intercept_close(ctx);
        self.apply_reduce_motion(ctx);
        self.track_desktop_drag(ctx, frame);
        self.drive_drag_out(ctx);
        self.service_download_pick(ctx);
        self.service_upload_pick(ctx);

        // A handle worker threads use to wake the UI when their answer lands,
        // rather than waiting for the next poll.
        self.service_tunnels(ctx);
        self.service_cwd_probes(ctx);
        self.service_x11_tests();
        self.drive_remote_follow(ctx);
        if let Some((tab, pane, action)) = self.dialogs.pending_end_action.take() {
            self.apply_end_action(tab, pane, action);
        }
        if self.repaint_ctx.is_none() {
            self.repaint_ctx = Some(ctx.clone());
            let output_ctx = ctx.clone();
            crate::embedded_terminal::set_output_waker(move || output_ctx.request_repaint());
        }
        // Leaving a terminal hands the keyboard back, so Tab moves focus again
        // on Home and in the SFTP browser. Ctrl+PageUp/PageDown is what gets
        // you here from inside a shell, where Tab belongs to the shell.
        if !matches!(self.active_tab, TabView::Terminal(_)) {
            ctx.memory_mut(|memory| memory.surrender_focus(terminal_keyboard_id()));
        }
        // Never sit on a workspace the strip is not showing: there would be no
        // tab to click to get back to it, and no way to leave it either.
        if self.active_tab == TabView::Sftp && !self.sftp.tab_open {
            self.active_tab = TabView::Home;
        }
        self.process_listing_events();

        // Close the parser-side authorization window before processing any
        // focus changes. The final active pane is re-authorized at frame end.
        self.sync_osc52_authorization(false);
        self.flush_gesture_prefs_save(ctx);
        self.flush_workspace_autosave(ctx);
        self.watch_edit_saves(ctx);
        self.process_transfer_events(ctx);
        self.process_hostkey_events();

        // Ctrl+Shift+wheel adjusts the persisted UI scale (unless locked).
        let scale_wheel = ctx.input(|input| ui_scale_wheel_factor(&input.events));
        if scale_wheel != 1.0 && !self.prefs.lock_ui_scale {
            let scaled = apply_ui_scale_zoom(self.prefs.ui_scale, scale_wheel);
            if scaled != self.prefs.ui_scale {
                self.prefs.ui_scale = scaled;
                self.defer_gesture_prefs_save(ctx);
            }
        }
        // A scale on trial that nobody answered goes back, and so does one
        // left behind when Settings closed: no answer is No.
        if let Some(trial) = self.settings_view.scale_trial {
            let now = ctx.input(|input| input.time);
            if crate::controllers::scale_trial::expired(&trial, now)
                || self.sessions_view.section_window != Some("Settings")
            {
                self.revert_scale_trial();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
        // Apply the preferred UI scale as the egui zoom factor. Deferred
        // while a pointer button is down so that dragging the Settings
        // slider does not re-scale the slider under the drag.
        let ui_scale = crate::ui_prefs::clamp_ui_scale(self.prefs.ui_scale);
        if ctx.zoom_factor() != ui_scale && !ctx.input(|input| input.pointer.any_down()) {
            ctx.set_zoom_factor(ui_scale);
        }
        // Apply the selected UI color scheme, rebuilding only when the
        // choice or (for System) the desktop mode changes. Switching back
        // to System is immediate and later desktop theme changes propagate.
        self.render.system_dark =
            ui_theme_dark_mode(crate::ui_prefs::UiTheme::System, ctx.system_theme());
        let effective_dark = ui_theme_dark_mode(self.prefs.ui_theme, ctx.system_theme());
        let ui_scheme_key = (
            self.prefs.look(),
            resolve_ui_scheme(&self.prefs),
            effective_dark,
            self.prefs.ui_accent,
        );
        if self.render.applied_ui_theme.as_ref() != Some(&ui_scheme_key) {
            let (look, scheme, dark, accent) = &ui_scheme_key;
            apply_look(ctx, *look, scheme, *dark, *accent);
            self.render.applied_ui_theme = Some(ui_scheme_key);
        }
        // Reinstall the terminal fonts when the global family, or the set
        // of families profiles name, changes.
        if self.render.applied_font_family.as_ref() != Some(&self.terminal_font_key()) {
            self.apply_terminal_font(ctx);
        }

        let focus_quick_connect = ctx
            .input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::K))
            || std::mem::take(&mut self.dialogs.quick_connect_requested);
        let (requested_mode, requested_collapsed) = quick_connect_sidebar_layout(
            self.prefs.sidebar_mode,
            self.prefs.sidebar_collapsed,
            focus_quick_connect,
        );
        if requested_mode != self.prefs.sidebar_mode
            || requested_collapsed != self.prefs.sidebar_collapsed
        {
            self.prefs.sidebar_mode = requested_mode;
            self.prefs.sidebar_collapsed = requested_collapsed;
            let _ = self.prefs.save();
        }
        let ctrl_shift = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
        // Ctrl+Shift+P toggles the command palette.
        if ctx.input_mut(|input| input.consume_key(ctrl_shift, egui::Key::P)) {
            self.palette.open = !self.palette.open;
            if self.palette.open {
                self.palette.query.clear();
                self.palette.selected = 0;
                self.palette.focus = true;
            }
        }
        let mut shortcut_action = ctx.input_mut(|input| {
            WORKSTATION_CHORDS.into_iter().find_map(|(key, modifiers)| {
                let action = workstation_shortcut(key, modifiers)?;
                if !input.consume_key(modifiers, key) {
                    return None;
                }
                // winit also reports Alt+digit as the digit typed, and the
                // tab that just became active would receive it as input.
                if let WorkstationShortcut::SelectTerminalTab(number) = action {
                    let digit = number.to_string();
                    input.events.retain(
                        |event| !matches!(event, egui::Event::Text(text) if *text == digit),
                    );
                }
                Some(action)
            })
        });
        // F10 opens the menus too, unless a terminal has the keys: there it
        // belongs to the program (mc and htop quit on it).
        if shortcut_action.is_none() {
            let terminal_has_keys =
                ctx.memory(|memory| memory.focused() == Some(terminal_keyboard_id()));
            if crate::controllers::terminal_workspace::f10_opens_menu_bar(terminal_has_keys)
                && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F10))
            {
                shortcut_action = Some(WorkstationShortcut::OpenMenuBar);
            }
        }
        // Ctrl+Tab and Ctrl+Shift+Tab were taken out of the input before egui
        // saw it (`raw_input_hook`); they arrive here.
        if let Some(cycle) = self.terminal_view.pending_tab_cycle.take() {
            shortcut_action = shortcut_action.or(Some(cycle));
        }
        // A command chosen in the palette last frame runs now: shortcut
        // commands fold into the dispatch below; the rest run directly.
        if let Some(command) = self.palette.pending_command.take() {
            if let Some(shortcut) = self.run_palette_command(ctx, command) {
                shortcut_action = shortcut_action.or(Some(shortcut));
            }
        }
        self.apply_shortcut(ctx, shortcut_action);

        let dropped: Vec<std::path::PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });

        // Drain terminal responses and writes that were authorized when
        // parsed. All parser authorization remains closed until every focus
        // mutation in this frame has completed.
        //
        // Working directories reported through OSC 7 are drained here too, and
        // collected rather than acted on: deciding what to do with one needs
        // `self`, which the pane loop has borrowed.
        let mut reported_cwds: Vec<(Option<crate::workspace_state::TabOrigin>, String)> =
            Vec::new();
        for tab in &self.terminal_tabs {
            for id in tab.bound() {
                // The terminal's own origin, read before it is taken mutably.
                let origin = self.terminals.origin(id).cloned();
                // `continue` rather than index: a pane naming a terminal the
                // store no longer holds is a missed pump, not a panic.
                let Some(terminal) = self.terminals.get_mut(id) else {
                    continue;
                };
                terminal.pump_responses();
                if let Some(copied) = terminal.take_clipboard() {
                    copy_text(ctx, copied);
                }
                if let Some(reported) = terminal.take_reported_cwd() {
                    // The pane's own origin, not the active tab's: a background
                    // session reporting its directory must not move a browser
                    // bound to the one on screen.
                    reported_cwds.push((origin, reported.path));
                    // It says where it is; no need to go and look.
                    self.cwd.probes.shell_reports_cwd(id);
                }
            }
        }
        self.apply_reported_cwds(&reported_cwds);
        self.drive_remote_follow(ctx);

        // Tab status dots: an exited pane beats background activity, and
        // viewing a tab marks its output as seen.
        let tab_indicators: Vec<TabIndicator> = {
            let active_tab = self.active_tab;
            // Liveness polls the child, so it needs the store mutably while the
            // seen-output baseline needs the tab mutably. Gather per tab first,
            // then apply — the same two reads, in the same order, without
            // holding both borrows at once.
            let pane_lists: Vec<Vec<TerminalId>> =
                self.terminal_tabs.iter().map(TerminalTab::bound).collect();
            let mut stats: Vec<(u64, bool)> = Vec::with_capacity(pane_lists.len());
            for ids in &pane_lists {
                let generation: u64 = ids
                    .iter()
                    .filter_map(|id| self.terminals.get(*id))
                    .map(EmbeddedTerminal::output_generation)
                    .sum();
                // A plain loop, not `.any()` over `filter_map`: the borrow a
                // closure takes from the store cannot escape it. Breaking on
                // the first exited pane keeps `.any()`'s short-circuit, which
                // matters because `is_running` polls the child.
                let mut any_exited = false;
                for id in ids {
                    if let Some(pane) = self.terminals.get_mut(*id) {
                        if !pane.is_running() {
                            any_exited = true;
                            break;
                        }
                    }
                }
                stats.push((generation, any_exited));
            }
            self.terminal_tabs
                .iter_mut()
                .enumerate()
                .map(|(index, tab)| {
                    let is_active = active_tab == TabView::Terminal(index);
                    let (generation, any_exited) = stats[index];
                    if is_active {
                        tab.seen_output = generation;
                    }
                    tab_indicator(any_exited, generation > tab.seen_output, is_active)
                })
                .collect()
        };

        let toolbar_height = responsive_toolbar_min_height(ui.available_width());
        // Application menu bar: every action routes through the same
        // command definitions as the palette (build_menu_bar), so menus and
        // palette never diverge. Runnable items feed pending_palette_command
        // (dispatched next frame); OpenPalette reveals the palette overlay.
        let modern = skin(ctx);
        let menu_bar = egui::Panel::top("menu_bar")
            // One surface with the toolbar under it.
            .show_separator_line(modern.is_none())
            .frame(match &modern {
                Some(_) => bar_frame(ctx, egui::Margin::symmetric(4, 1)),
                None => line_within(bar_frame(ctx, egui::Margin::symmetric(4, 1)), LINE_BELOW),
            });
        menu_bar.show(ui, |ui| {
            let has_terminal = matches!(self.active_tab, TabView::Terminal(_));
            let sessions = self.model.session_names();
            let snippets: Vec<String> = self
                .prefs
                .snippets
                .iter()
                .map(|snippet| snippet.name.clone())
                .collect();
            let menus = build_menu_bar(
                has_terminal,
                &sessions,
                &snippets,
                env!("CARGO_PKG_VERSION"),
            );
            let open_first = std::mem::take(&mut self.terminal_view.focus_menu_bar);
            match menu_bar_ui(ui, &menus, open_first) {
                Some(MenuCommand::Run(command)) => self.palette.pending_command = Some(command),
                Some(MenuCommand::OpenPalette) => {
                    self.palette.open = true;
                    self.palette.query.clear();
                    self.palette.selected = 0;
                }
                None => {}
            }
        });

        let gradients = self.prefs.shaded();
        self.show_toolbar(ui, gradients, toolbar_height);

        let remote_session_context = self.remote_session_context().map(str::to_owned);
        let (mode, restore) = crate::controllers::sidebar_context::sidebar_for_context(
            self.prefs.sidebar_mode,
            self.sidebar.restore,
            remote_session_context.is_some(),
        );
        self.sidebar.restore = restore;
        if mode != self.prefs.sidebar_mode {
            // Not select_sidebar_mode: an automatic move must not reopen a
            // sidebar the user collapsed.
            self.prefs.sidebar_mode = mode;
            let _ = self.prefs.save();
        }

        // Edge to edge, no separator: the selected tab runs into the sidebar.
        egui::Panel::left("activity_rail")
            .resizable(false)
            .exact_size(rail_width(ctx))
            .show_separator_line(modern.is_some())
            .frame(match &modern {
                Some(skin) => line_within(
                    egui::Frame::new()
                        .fill(skin.side)
                        .inner_margin(egui::Margin {
                            top: 6,
                            ..Default::default()
                        }),
                    LINE_RIGHT,
                ),
                None => egui::Frame::new().fill(rail_fill(&ctx.global_style().visuals)),
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = if modern.is_some() { 4.0 } else { 1.0 };
                for mode in available_sidebar_modes(remote_session_context.is_some()) {
                    let selected = self.prefs.sidebar_mode == mode && !self.prefs.sidebar_collapsed;
                    let hover = if selected {
                        format!("{} sidebar (click to hide, Ctrl+Shift+B)", mode.label())
                    } else {
                        format!("{} sidebar", mode.label())
                    };
                    let rail = rail_tab(ui, mode, selected, gradients).on_hover_text(hover);
                    accessible_name(&rail, &format!("{} sidebar", mode.label()));
                    if rail.clicked() {
                        self.click_sidebar_rail(mode);
                    }
                }
            });

        if !self.prefs.sidebar_collapsed {
            // A small window caps the sidebar (controllers::narrow_layout).
            // egui remembers a panel's width, so when the cap moves the
            // remembered width is dropped and the panel reopens at the saved
            // width within the new range: it shrinks with the window and
            // grows back with it.
            let window_width = ctx.content_rect().width();
            let (min_width, max_width) =
                crate::controllers::narrow_layout::sidebar_width_range(window_width);
            if self.sidebar.cap.is_some_and(|cap| cap != max_width) {
                ctx.data_mut(|data| {
                    data.remove::<egui::containers::panel::PanelState>(egui::Id::new(
                        "contextual_sidebar",
                    ))
                });
            }
            self.sidebar.cap = Some(max_width);
            let sidebar = egui::Panel::left("contextual_sidebar")
                .resizable(!self.prefs.lock_panel_resizing)
                .default_size(crate::controllers::narrow_layout::sidebar_width(
                    self.prefs.sidebar_width,
                    window_width,
                ))
                .size_range(min_width..=max_width)
                .frame(line_within(bar_frame(ctx, SIDEBAR_MARGIN), LINE_RIGHT))
                .show(ui, |ui| {
                    Self::paint_surface(ui, gradients);
                    // Persistent quick connect stays above the mode content,
                    // in every sidebar mode.
                    self.show_quick_connect(ui, focus_quick_connect);
                    if modern.is_some() {
                        ui.add_space(6.0);
                    } else {
                        ui.separator();
                    }
                    // The files mode lays itself out with panels and must not
                    // be wrapped in a scroll area: a listing that fills the
                    // height it is given needs a bounded region, and a
                    // scrolling parent hands it unbounded height instead. It
                    // scrolls its own listing, in both axes, because the
                    // five-column names extend rather than wrap.
                    //
                    // The other three modes wrap and never overflow, so one
                    // scrolling column is the right shape for them and they
                    // never show a horizontal bar.
                    if self.prefs.sidebar_mode == SidebarMode::RemoteFiles {
                        match remote_session_context.as_deref() {
                            Some(session_name) => match self.ended_remote_pane(session_name) {
                                Some(ended) => self.show_ended_remote_pane(ui, session_name, ended),
                                None => self.show_remote_files_sidebar(ui, session_name),
                            },
                            // No remote side — a local terminal, or Home. Show
                            // this machine's files rather than throwing the
                            // user back to Sessions, which is what it used to
                            // do and which made the mode unusable from a local
                            // shell.
                            None => self.show_local_files_sidebar(ui),
                        }
                    } else {
                        egui::ScrollArea::both()
                            .id_salt("contextual_sidebar_scroll")
                            .show(ui, |ui| match self.prefs.sidebar_mode {
                                SidebarMode::Sessions => self.show_sessions_sidebar(ui),
                                SidebarMode::Tools => self.show_tools_sidebar(ui),
                                SidebarMode::Snippets => self.show_snippets_sidebar(ui),
                                // Handled above, with panels.
                                SidebarMode::RemoteFiles => {}
                            });
                    }
                });
            let is_resizing = ctx
                .read_response(egui::Id::new("contextual_sidebar").with("__resize"))
                .is_some_and(|response| response.dragged());
            if let Some(width) = sidebar_width_to_persist(
                self.prefs.sidebar_width,
                sidebar.response.rect.width(),
                self.sidebar.resizing,
                is_resizing,
            ) {
                self.prefs.sidebar_width = width;
                let _ = self.prefs.save();
            }
            self.sidebar.resizing = is_resizing;
        } else {
            // Collapsed: the mode content is hidden to reclaim width, but a
            // slim quick-connect strip stays so quick connect is available
            // regardless of collapse state.
            egui::Panel::left("quick_connect")
                .resizable(false)
                .exact_size(MIN_SIDEBAR_WIDTH)
                .frame(line_within(bar_frame(ctx, SIDEBAR_MARGIN), LINE_RIGHT))
                .show(ui, |ui| {
                    Self::paint_surface(ui, gradients);
                    self.show_quick_connect(ui, focus_quick_connect);
                });
            self.sidebar.resizing = false;
        }

        self.show_status_bar(ui, gradients);

        // Remote-session status bar (must register before the CentralPanel).
        self.show_host_stats_bar(ui);

        let hovered_terminal_pane = self.show_central_panel(ui, gradients, &tab_indicators);

        if !dropped.is_empty() {
            // The SFTP browser now lives in its own window, so a remote-file
            // drop is accepted whenever that window is open - not when some
            // tab happens to be selected.
            let workspace_browser_visible = self.active_tab == TabView::Sftp;
            let contextual_sidebar_visible = contextual_sidebar_visible_for_drop(
                matches!(self.active_tab, TabView::Terminal(_)),
                self.prefs.sidebar_mode,
                self.prefs.sidebar_collapsed,
            );
            let remote_session_for_drop = match hovered_terminal_pane {
                Some((tab_index, pane_index)) => {
                    self.terminal_tabs.get(tab_index).and_then(|tab| {
                        remote_file_drop_target_session(
                            &self.terminals.origins_for(&tab.bound()),
                            pane_index,
                        )
                        .map(str::to_owned)
                    })
                }
                None => self.remote_session_context().map(str::to_owned),
            };
            if accepts_remote_file_drop(
                workspace_browser_visible,
                contextual_sidebar_visible,
                remote_session_for_drop.as_deref(),
                self.transfers.browser.browser_session(),
                self.transfers.browser.browser_provenance(),
            ) {
                self.handle_dropped_uploads(&dropped, ctx);
            }
        }

        // Flush any queued clipboard text (e.g. "Copy SSH command") through
        // egui, which keeps ownership alive for the OS clipboard.
        if let Some(text) = self.terminal_view.pending_clipboard.take() {
            copy_text(ctx, text);
        }

        // Overlay the command palette and link-confirmation dialog on top.
        self.show_command_palette(ctx);
        self.show_link_dialog(ctx);
        self.show_section_window(ctx);
        self.show_shortcuts_window(ctx);
        self.show_about_window(ctx);
        self.show_session_wizard(ctx);
        self.poll_launch_update_check();
        // Its answer arrives on a channel, not as input: without a frame
        // scheduled, an idle window would not show the chip until something
        // else (a mouse move) happened to repaint it.
        if self.updates.launch_check.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        self.show_update_window(ctx);
        self.show_group_edit_window(ctx);
        self.show_paste_confirmation(ctx);
        self.show_quit_confirmation(ctx);
        self.show_edit_conflict(ctx);
        self.show_session_move_window(ctx);
        // Top level rather than inside the SFTP workspace, so a row action taken
        // from the contextual sidebar gets the same dialog.
        self.show_sftp_entry_prompt(ctx);
        self.show_local_delete_prompt(ctx);
        self.show_session_delete_confirmation(ctx);
        self.show_ftp_password_prompt(ctx);
        self.show_certificate_prompt(ctx);

        // Re-authorize only after keyboard, pointer, dialog, and tab/pane
        // mutations have settled on the final active pane for this frame.
        self.sync_osc52_authorization(true);

        // A safety net, not the update mechanism: output and exits wake the UI
        // through `embedded_terminal::set_output_waker`, input wakes it through
        // winit, and blinking text schedules its own flips. This only bounds
        // how stale anything without its own wake-up can get.
        if !self.terminal_tabs.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}
