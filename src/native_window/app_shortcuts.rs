//! Palette commands and workstation shortcuts, applied each frame.

use super::*;

impl NativeWorkstationApp {
    /// Run a command chosen in the palette last frame. A shortcut command is
    /// handed back to fold into this frame's shortcut dispatch.
    pub(super) fn run_palette_command(
        &mut self,
        ctx: &eframe::egui::Context,
        command: PaletteCommand,
    ) -> Option<WorkstationShortcut> {
        match command {
            PaletteCommand::Shortcut(shortcut) => return Some(shortcut),
            PaletteCommand::OpenSection(section) => {
                self.open_section(section);
            }
            PaletteCommand::OpenSession(name) => {
                self.open_into_blank_pane(|app| app.open_session_terminal(&name))
            }
            PaletteCommand::SendSnippet(name) => {
                if let TabView::Terminal(index) = self.active_tab {
                    self.send_snippet(index, &name);
                }
            }
            PaletteCommand::CheckForUpdates => self.open_update_window(),
            PaletteCommand::SaveTerminalText => {
                if let TabView::Terminal(index) = self.active_tab {
                    self.save_terminal_text(index);
                }
            }
            PaletteCommand::PrintTerminalText => {
                if let TabView::Terminal(index) = self.active_tab {
                    self.print_terminal_text(index);
                }
            }
            PaletteCommand::ShowShortcuts => self.dialogs.shortcuts_open = true,
            PaletteCommand::About => self.dialogs.about_open = true,
            PaletteCommand::NewSession => self.open_session_wizard(),
            PaletteCommand::QuickConnect => {
                // Picked up at the top of the next frame, where Ctrl+K is.
                self.dialogs.quick_connect_requested = true;
                ctx.request_repaint();
            }
            PaletteCommand::ClearScrollback => {
                if let TabView::Terminal(index) = self.active_tab {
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
            PaletteCommand::ToggleBroadcast => {
                if let TabView::Terminal(index) = self.active_tab {
                    self.toggle_split_broadcast(index);
                }
            }
            PaletteCommand::ToggleHostStats => {
                self.prefs.host_stats.enabled = !self.prefs.host_stats.enabled;
                let _ = self.prefs.save();
            }
            PaletteCommand::RenameTab
            | PaletteCommand::DuplicateTab
            | PaletteCommand::CloseOtherTabs
            | PaletteCommand::OpenSessionLog => {
                if let TabView::Terminal(index) = self.active_tab {
                    match command {
                        PaletteCommand::RenameTab => self.begin_tab_rename(index),
                        PaletteCommand::DuplicateTab => self.duplicate_tab(index),
                        PaletteCommand::CloseOtherTabs => self.close_other_tabs(index),
                        _ => self.open_tab_log(index),
                    }
                }
            }
            PaletteCommand::Sidebar(mode) => self.select_sidebar_mode(mode),
            PaletteCommand::SplitInto(preset) => self.split_into_preset(preset),
            PaletteCommand::EmptySplit => {
                let orientation = split_direction_from_workspace(self.prefs.split_orientation);
                self.open_split_tab(orientation);
            }
            PaletteCommand::RemoteFiles(button) => {
                self.sidebar.pending_remote_files_button = Some(button);
                ctx.request_repaint();
            }
            PaletteCommand::ToggleFollow => {
                self.set_remote_follow(!self.prefs.sftp_auto_follow);
            }
            PaletteCommand::UploadEdits(session, path) => {
                if let Some(edit) = self.open_edit(&session, &path) {
                    self.apply_open_edit_action(ctx, OpenEditAction::Upload(edit));
                }
            }
            PaletteCommand::FinishEditing(session, path) => {
                if let Some(edit) = self.open_edit(&session, &path) {
                    self.apply_open_edit_action(ctx, OpenEditAction::Done(edit));
                }
            }
        }
        None
    }

    /// Do what a workstation shortcut (or the palette, or a menu) asked for.
    pub(super) fn apply_shortcut(
        &mut self,
        ctx: &eframe::egui::Context,
        shortcut_action: Option<WorkstationShortcut>,
    ) {
        use eframe::egui;
        match shortcut_action {
            Some(WorkstationShortcut::OpenLocalTerminal) => {
                self.open_into_blank_pane(Self::open_local_terminal)
            }
            Some(WorkstationShortcut::CloseActiveTerminal) => {
                if let TabView::Terminal(index) = self.active_tab {
                    self.close_terminal_tab(index);
                }
            }
            // Both split shortcuts route through the controller's mapping
            // rather than repeating it here, so the shortcut and the direction
            // cannot drift apart.
            Some(shortcut @ WorkstationShortcut::SplitActiveTerminalPane)
            | Some(shortcut @ WorkstationShortcut::SplitActiveTerminalPaneDown) => {
                if let Some(direction) = split_direction_for_shortcut(shortcut) {
                    self.split_here(direction);
                }
            }
            Some(WorkstationShortcut::NextTerminalPane) => {
                if let TabView::Terminal(index) = self.active_tab {
                    if let Some(tab) = self.terminal_tabs.get_mut(index) {
                        if let Some(pane) =
                            next_terminal_pane_index(tab.active_pane_index(), tab.panes.len())
                        {
                            tab.active_pane = pane;
                        }
                    }
                }
            }
            Some(WorkstationShortcut::PreviousTerminalPane) => {
                if let TabView::Terminal(index) = self.active_tab {
                    if let Some(tab) = self.terminal_tabs.get_mut(index) {
                        if let Some(pane) =
                            previous_terminal_pane_index(tab.active_pane_index(), tab.panes.len())
                        {
                            tab.active_pane = pane;
                        }
                    }
                }
            }
            Some(WorkstationShortcut::FocusTerminalSearch) => {
                if should_focus_terminal_search(
                    WorkstationShortcut::FocusTerminalSearch,
                    matches!(self.active_tab, TabView::Terminal(_)),
                ) {
                    self.terminal_view.focus_search = true;
                }
            }
            Some(
                shortcut @ (WorkstationShortcut::IncreaseTerminalFontSize
                | WorkstationShortcut::DecreaseTerminalFontSize
                | WorkstationShortcut::ResetTerminalFontSize),
            ) => {
                let profile = match self.active_tab {
                    TabView::Terminal(index) => self
                        .terminal_tabs
                        .get(index)
                        .and_then(|tab| tab.profile.clone()),
                    // Neither has a terminal profile to scale.
                    TabView::Home | TabView::Sftp => None,
                };
                if apply_terminal_font_size_shortcut_for_profile(
                    &mut self.prefs,
                    profile.as_deref(),
                    shortcut,
                ) {
                    let _ = self.prefs.save();
                }
            }
            Some(WorkstationShortcut::ToggleFullscreen) => {
                let fullscreen = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
            }
            Some(WorkstationShortcut::ToggleSidebar) => {
                self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
                let _ = self.prefs.save();
            }
            Some(WorkstationShortcut::OpenSettings) => self.open_section("Settings"),
            Some(WorkstationShortcut::FocusRemoteFiles) => {
                if self.remote_session_context().is_some() {
                    if self.prefs.sidebar_mode != SidebarMode::RemoteFiles
                        || self.prefs.sidebar_collapsed
                    {
                        self.prefs.sidebar_mode = SidebarMode::RemoteFiles;
                        self.prefs.sidebar_collapsed = false;
                        let _ = self.prefs.save();
                    }
                    self.sidebar.focus_remote_files = true;
                } else {
                    self.notices
                        .info("Remote files needs an SSH session tab: open or select one first");
                }
            }
            Some(WorkstationShortcut::OpenMenuBar) => {
                self.terminal_view.focus_menu_bar = true;
                ctx.request_repaint();
            }
            Some(WorkstationShortcut::Quit) => {
                // The same request as the window's close button, so it passes
                // through the same confirmation.
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(WorkstationShortcut::ToggleMaximizedPane) => {
                if let TabView::Terminal(index) = self.active_tab {
                    if let Some(tab) = self.terminal_tabs.get_mut(index) {
                        tab.maximized = !tab.maximized;
                    }
                }
            }
            Some(
                shortcut @ (WorkstationShortcut::MoveTerminalTabLeft
                | WorkstationShortcut::MoveTerminalTabRight),
            ) => {
                if let TabView::Terminal(index) = self.active_tab {
                    let left = shortcut == WorkstationShortcut::MoveTerminalTabLeft;
                    if let Some(target) = tab_move_target(index, left, self.terminal_tabs.len()) {
                        self.move_terminal_tab(index, target);
                    }
                }
            }
            Some(WorkstationShortcut::NextTerminalTab) => {
                self.active_tab = self.cycled_view(true);
            }
            Some(WorkstationShortcut::PreviousTerminalTab) => {
                self.active_tab = self.cycled_view(false);
            }
            Some(WorkstationShortcut::SelectTerminalTab(number)) => {
                if let Some(index) = crate::controllers::terminal_workspace::tab_for_number(
                    number,
                    self.terminal_tabs.len(),
                ) {
                    self.active_tab = TabView::Terminal(index);
                }
            }
            None => {}
        }
    }
}
