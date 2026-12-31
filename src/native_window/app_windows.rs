//! Small windows: shortcuts, about, quit, links.

use super::*;

impl NativeWorkstationApp {
    /// Help > Keyboard shortcuts: every chord in one place, so learning them
    /// does not mean opening each menu in turn.
    pub(super) fn show_shortcuts_window(&mut self, ctx: &eframe::egui::Context) {
        if !self.dialogs.shortcuts_open {
            return;
        }
        let closed = show_os_window(
            ctx,
            "keyboard-shortcuts",
            "Keyboard shortcuts",
            [520.0, 600.0],
            |ui| {
                eframe::egui::ScrollArea::vertical().show(ui, |ui| {
                    eframe::egui::Grid::new("keyboard-shortcuts")
                        .num_columns(2)
                        .spacing([16.0, 4.0])
                        .striped(true)
                        .show(ui, |ui| {
                            for (keys, action) in
                                crate::controllers::command_palette::keyboard_shortcuts()
                            {
                                ui.label(eframe::egui::RichText::new(keys).monospace());
                                ui.label(action);
                                ui.end_row();
                            }
                        });
                });
            },
        );
        if closed {
            self.dialogs.shortcuts_open = false;
        }
    }

    /// Help > About: what this is, which version, under what license, and
    /// where it lives.
    pub(super) fn show_about_window(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align, Layout, RichText};

        if !self.dialogs.about_open {
            return;
        }
        let logo = self.logo_texture(ctx);
        let closed = show_os_window(ctx, "about", "About OpenXterm", [420.0, 360.0], |ui| {
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.add_space(12.0);
                ui.add(eframe::egui::Image::new((
                    logo.id(),
                    eframe::egui::vec2(72.0, 72.0),
                )));
                ui.label(match skin(ui.ctx()) {
                    Some(_) => RichText::new("OpenXterm").font(medium(22.0)),
                    None => RichText::new("OpenXterm")
                        .size(26.0)
                        .strong()
                        .color(ui.visuals().selection.bg_fill),
                });
                ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).strong());
                let identity = crate::build_identity();
                if identity.commit.is_some() {
                    ui.label(RichText::new(identity.describe()).weak().monospace())
                        .on_hover_text(identity.commit.clone().unwrap_or_default());
                }
                ui.add_space(6.0);
                ui.label(RichText::new(env!("CARGO_PKG_DESCRIPTION")).weak());
                ui.add_space(12.0);
                ui.label(format!(
                    "Released under the {} license.",
                    env!("CARGO_PKG_LICENSE")
                ));
                ui.hyperlink_to("Source code and issues", env!("CARGO_PKG_REPOSITORY"));
                ui.add_space(12.0);
                ui.label(
                    RichText::new(
                        "SSH and SFTP are the system's OpenSSH. Bundled fonts keep \
                         their own licenses, shipped beside the program.",
                    )
                    .weak()
                    .small(),
                );
            });
        });
        if closed {
            self.dialogs.about_open = false;
        }
    }

    /// The application icon as a texture, decoded and uploaded once.
    pub(super) fn logo_texture(
        &mut self,
        ctx: &eframe::egui::Context,
    ) -> eframe::egui::TextureHandle {
        self.render
            .logo
            .get_or_insert_with(|| {
                let icon = window_icon();
                let image = eframe::egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                ctx.load_texture("openxterm-logo", image, Default::default())
            })
            .clone()
    }

    /// What quitting now would cut off: remote terminals still running,
    /// tunnels still up, transfers not finished.
    pub(super) fn quit_activity(&mut self) -> crate::controllers::quit_guard::QuitActivity {
        let connections = self
            .terminals
            .entries
            .values_mut()
            .filter(|entry| !matches!(entry.kind, TabKind::Local | TabKind::Terminal))
            .filter_map(|entry| entry.terminal.is_running().then_some(()))
            .count();
        let tunnels = self
            .tunnels
            .processes
            .values_mut()
            .filter_map(|process| matches!(process.child.try_wait(), Ok(None)).then_some(()))
            .count();
        // An edit is unsaved while the local copy differs from what was last
        // downloaded or uploaded. Read here, at quit time only: these are
        // files a person is editing, small, and few.
        let unsaved_edits = self
            .transfers
            .browser
            .active_edits()
            .iter()
            .filter(|edit| {
                match (
                    std::fs::read(&edit.local_path),
                    std::fs::read(edit.base_path()),
                ) {
                    (Ok(local), Ok(base)) => local != base,
                    // Cannot tell: say so rather than lose it quietly.
                    _ => true,
                }
            })
            .count();
        crate::controllers::quit_guard::QuitActivity {
            connections,
            tunnels,
            transfers: self.model.unfinished_transfer_count(),
            unsaved_edits,
        }
    }

    /// Hold a close request that would end live work until the user confirms
    /// it. Every way out (the window's close button, Quit in the menus,
    /// Ctrl+Shift+Q, the tab menu) arrives here as the same request.
    pub(super) fn intercept_close(&mut self, ctx: &eframe::egui::Context) {
        if !ctx.input(|input| input.viewport().close_requested()) || self.dialogs.quit_confirmed {
            return;
        }
        let activity = self.quit_activity();
        if let Some(prompt) =
            crate::controllers::quit_guard::quit_prompt(activity, self.prefs.confirm_quit)
        {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::CancelClose);
            self.dialogs.pending_quit = Some(PendingQuit {
                prompt,
                stop_asking: false,
            });
        }
    }

    /// The quit confirmation: what will end, then Quit or Cancel.
    /// Whether to reduce motion now: the preference, or the desktop's.
    pub(super) fn reduce_motion(&self) -> bool {
        crate::controllers::motion::reduces_motion(
            self.prefs.reduce_motion,
            self.render.desktop_reduces_motion,
        )
    }

    /// egui's own animations (a group opening, the scrollbar growing) jump
    /// to their end with motion reduced. Checked every frame rather than when
    /// the preference changes: a theme change replaces the whole style.
    pub(super) fn apply_reduce_motion(&self, ctx: &eframe::egui::Context) {
        let wanted = if self.reduce_motion() {
            0.0
        } else {
            eframe::egui::Style::default().animation_time
        };
        if ctx.style().animation_time != wanted {
            ctx.all_styles_mut(|style| style.animation_time = wanted);
        }
    }

    /// A dialog closed: give the keyboard back to whoever had it when it
    /// opened ([`dialog_take_keyboard`]).
    /// After the session editor saves, the list's cursor follows the session
    /// as saved ([`crate::controllers::listing_keys::cursor_after_save`]).
    pub(super) fn select_saved_session(&mut self, edited: Option<&str>, saved: String) {
        self.sessions_view.selected = crate::controllers::listing_keys::cursor_after_save(
            self.sessions_view.selected.as_deref(),
            edited,
            &saved,
        );
    }

    pub(super) fn dialog_give_keyboard_back(
        &mut self,
        ctx: &eframe::egui::Context,
        dialog: eframe::egui::Id,
    ) {
        use crate::controllers::dialog_focus::{focus_after, KeyboardOwner};
        let opener = ctx
            .data_mut(|data| {
                let opener = data.get_temp::<DialogOpener>(dialog);
                data.remove::<DialogOpener>(dialog);
                opener
            })
            .map_or(KeyboardOwner::Other, |opener| opener.0);
        let terminal_shown = matches!(self.active_tab, TabView::Terminal(_));
        match focus_after(opener, terminal_shown) {
            // Registered every frame a terminal tab is drawn.
            Some(KeyboardOwner::Terminal) => {
                ctx.memory_mut(|memory| memory.request_focus(terminal_keyboard_id()))
            }
            // Through the listing's own response, next frame, so the focus
            // never names a widget that is not in the tree.
            Some(KeyboardOwner::RemoteFiles) => self.sidebar.focus_remote_files = true,
            Some(KeyboardOwner::Sessions) => self.sessions_view.focus = true,
            Some(KeyboardOwner::Workspace) => self.sftp.focus_workspace = true,
            Some(KeyboardOwner::Other) | None => {}
        }
    }

    pub(super) fn show_quit_confirmation(&mut self, ctx: &eframe::egui::Context) {
        use crate::controllers::dialog_focus::Dialog;
        use eframe::egui::{Align2, RichText, Window};

        let dialog_id = eframe::egui::Id::new("quit-confirmation");
        let Some(pending) = self.dialogs.pending_quit.as_mut() else {
            return;
        };
        let mut decision: Option<bool> = None;
        let mut open = true;
        Window::new(pending.prompt.headline.as_str())
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                for line in &pending.prompt.consequences {
                    ui.label(format!("\u{2022} {line}"));
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Saved sessions and the tab layout are kept.").weak());
                ui.add_space(8.0);
                let stop = checkbox(ui, &mut pending.stop_asking, "Don't ask again")
                    .on_hover_text("Turn it back on in Settings > General");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let quit = ui.button(RichText::new("Quit").strong());
                    let cancel = ui.button("Cancel");
                    // Enter answers with the focused button; it starts on the
                    // default.
                    dialog_take_keyboard(dialog_id, dialog_default(Dialog::Quit, &quit, &cancel));
                    dialog_focus_ring(&stop, &cancel);
                    if quit.clicked() {
                        decision = Some(true);
                    }
                    if cancel.clicked() {
                        decision = Some(false);
                    }
                });
            });
        if !open || dialog_escape(ctx) {
            decision = decision.or(Some(false));
        }
        let Some(quit) = decision else {
            return;
        };
        let Some(pending) = self.dialogs.pending_quit.take() else {
            return;
        };
        self.dialog_give_keyboard_back(ctx, dialog_id);
        if !quit {
            return;
        }
        if pending.stop_asking {
            self.prefs.confirm_quit = false;
            let _ = self.prefs.save();
        }
        self.dialogs.quit_confirmed = true;
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
    }

    pub(super) fn show_section_window(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::ScrollArea;

        if self.sessions_view.section_window != Some("Settings") {
            // Its window is gone, so the next one has to be found anew.
            self.settings_view.above = None;
        }
        let Some(section) = self.sessions_view.section_window else {
            return;
        };
        let (width, height) = section_window_size(section);
        // Anything the window opens as a tab (a ping, a telnet session, a
        // saved session's Connect) is what the user wants to look at next,
        // and the window was left covering it.
        let tabs_before = self.terminal_tabs.len();
        let section_count = self.model.session_names().len();
        if section == "Settings" {
            // Its own pages list runs to the window's edges, and each page
            // scrolls beside it rather than the two scrolling as one.
            let frame = eframe::egui::Frame::new().fill(ctx.style().visuals.panel_fill);
            // Always above the main window, so it is not lost behind it. X11
            // is told so; Wayland gives an application no way to ask, and
            // there Settings is drawn inside the main window instead.
            let main = self.render.window_pointer.as_ref();
            let closed = match main.and_then(|pointer| Some(pointer.as_ref()?.window())) {
                Some(main) => {
                    let above = self
                        .settings_view
                        .above
                        .get_or_insert_with(|| crate::x11_stacking::KeepAbove::new(main, section));
                    if above.poll() {
                        ctx.request_repaint();
                    }
                    let id = ("section-window", section);
                    let kind = eframe::egui::X11WindowType::Dialog;
                    show_os_window_framed(ctx, id, section, [width, height], frame, kind, |ui| {
                        self.show_settings(ui)
                    })
                }
                None => show_inside_main_window(ctx, section, [width, height], frame, |ui| {
                    self.show_settings(ui)
                }),
            };
            if closed {
                self.sessions_view.section_window = None;
            }
            return;
        }
        let closed = show_os_window(
            ctx,
            ("section-window", section),
            section,
            [width, height],
            |ui| {
                // A scroll bar of its own beside the content, not one floating
                // over it: settings groups span the width, and their right
                // border would otherwise sit under the bar.
                ui.spacing_mut().scroll = eframe::egui::style::ScrollStyle::solid();
                ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .id_salt(("section-window", section))
                    .show(ui, |ui| {
                        ui.label(section_detail_text(section, section_count));
                        ui.add_space(6.0);
                        match section {
                            "SSH Sessions" => self.show_ssh_sessions(ui),
                            "Secure Credentials" => self.show_secure_credentials(ui),
                            "Local Terminal" => self.show_local_terminal(ui),
                            "Network Tools" => self.show_network_tools(ui),
                            "Port Forwarding" => self.show_port_forwarding(ui),
                            "X11 / Remote GUI" => self.show_x11_diagnostics(ui),
                            _ => {}
                        }
                    });
            },
        );
        let mut open = !closed;
        if self.terminal_tabs.len() > tabs_before {
            open = false;
        }
        if !open {
            self.sessions_view.section_window = None;
        }
    }

    /// Open `section` as a pop-over. Also keeps `active_section` in step so the
    /// status bar and any section-keyed lookups still agree with what is shown.
    ///
    /// The SFTP browser is the exception: it has its own operating-system
    /// window rather than a pop-over inside this one, so every route that used
    /// to open it as a section — the ribbon, the Tools sidebar, the command
    /// palette, the menu bar — opens that window instead. Handling it here
    /// rather than at each call site is what keeps them from drifting apart.
    pub(super) fn open_section(&mut self, section: &'static str) {
        self.model.select_section(section);
        if section == "SFTP Browser" {
            self.open_sftp_workspace_tab();
            return;
        }
        if section == "Settings" && self.sessions_view.section_window != Some(section) {
            self.settings_view.focus_search = true;
            self.settings_view.result = None;
        }
        self.sessions_view.section_window = Some(section);
    }

    /// that (on Follow) clears `warn_before_following_links`.
    pub(super) fn show_link_dialog(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, Window};

        let Some(url) = self.dialogs.pending_link.clone() else {
            return;
        };
        let mut decision: Option<bool> = None; // Some(true)=follow, Some(false)=cancel
        Window::new("Follow link?")
            .collapsible(false)
            .resizable(true)
            .movable(true)
            .default_pos(ctx.content_rect().center())
            .pivot(Align2::CENTER_CENTER)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label("Open this link in your browser?");
                ui.add_space(4.0);
                ui.monospace(&url);
                ui.add_space(8.0);
                checkbox(
                    ui,
                    &mut self.dialogs.link_dialog_dont_ask,
                    "Don't ask again",
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(primary_button(ui.ctx(), "Follow")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        decision = Some(false);
                    }
                });
            });
        // Esc cancels.
        if ctx.input(|input| input.key_pressed(eframe::egui::Key::Escape)) {
            decision = Some(false);
        }
        if let Some(follow) = decision {
            let (open, warn_next) = link_dialog_outcome(follow, self.dialogs.link_dialog_dont_ask);
            if open {
                ctx.open_url(eframe::egui::OpenUrl::same_tab(url));
            }
            if warn_next != self.prefs.warn_before_following_links {
                self.prefs.warn_before_following_links = warn_next;
                let _ = self.prefs.save();
            }
            self.dialogs.pending_link = None;
            self.dialogs.link_dialog_dont_ask = false;
        }
    }

    pub(super) fn click_sidebar_rail(&mut self, mode: SidebarMode) {
        let (selected, collapsed) =
            sidebar_rail_click(self.prefs.sidebar_mode, self.prefs.sidebar_collapsed, mode);
        if selected != self.prefs.sidebar_mode || collapsed != self.prefs.sidebar_collapsed {
            self.prefs.sidebar_mode = selected;
            self.prefs.sidebar_collapsed = collapsed;
            let _ = self.prefs.save();
        }
    }

    /// Render the persistent quick-connect field and act on Enter. Lives
    /// above every sidebar mode and stays visible when the sidebar body is
    /// collapsed, so quick connect is always reachable (issue #149).
    pub(super) fn show_quick_connect(&mut self, ui: &mut eframe::egui::Ui, focus: bool) {
        let action = quick_connect_ui(ui, &mut self.model.sidebar_filter, focus);
        if action.local_terminal {
            self.open_local_terminal();
        }
        if action.into_list {
            if self.prefs.sidebar_mode != SidebarMode::Sessions || self.prefs.sidebar_collapsed {
                self.prefs.sidebar_mode = SidebarMode::Sessions;
                self.prefs.sidebar_collapsed = false;
                let _ = self.prefs.save();
            }
            self.sessions_view.focus = true;
        }
        if action.submit {
            if let Some(name) = self.model.take_quick_connect_session() {
                self.open_into_blank_pane(|app| app.open_session_terminal(&name));
            } else if !self.model.sidebar_filter.trim().is_empty() {
                self.notices.error(format!(
                    "No saved session matches '{}'",
                    self.model.sidebar_filter.trim()
                ));
            }
        }
    }
}
