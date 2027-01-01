//! The central panel: home, terminal tabs, the SFTP workspace.

use super::*;

/// A tab's height in the modern look.
pub(super) const TAB_HEIGHT: f32 = 24.0;

/// The tab strip's margin in the modern look.
const TAB_STRIP_MARGIN: eframe::egui::Margin = eframe::egui::Margin::symmetric(6, 2);

impl NativeWorkstationApp {
    /// The central panel: home, terminal tabs, the SFTP workspace. Returns
    /// the terminal pane under the pointer, as `(tab, pane)`, for file drops.
    pub(super) fn show_central_panel(
        &mut self,
        ui: &mut eframe::egui::Ui,
        gradients: bool,
        tab_indicators: &[TabIndicator],
    ) -> Option<(usize, usize)> {
        use eframe::egui;
        let ctx = &ui.ctx().clone();
        let mut hovered_terminal_pane = None;
        let modern = skin(ctx);
        // The modern look's terminal runs to the window's edges, so the strip
        // and each page keep margins of their own.
        let panel = match &modern {
            Some(skin) => egui::CentralPanel::default().frame(egui::Frame::new().fill(skin.base)),
            None => egui::CentralPanel::default(),
        };
        panel.show(ui, |ui| {
            // The tab strip gets the same lit band as the toolbar above it, so
            // the two read as one piece of chrome with the terminal below them.
            // Reserved before the strip is built and filled in after, because the
            // band's height is only known once the tabs have claimed their rows.
            let strip_surface = ui.painter().add(egui::Shape::Noop);
            // Zeroed before the strip, not after: closing the row advances the
            // cursor by the row's height *plus* item_spacing, so a terminal
            // would start three pixels below the tab that is supposed to be
            // sitting on it.
            let terminal_below = matches!(
                self.active_tab,
                TabView::Terminal(index) if index < self.terminal_tabs.len()
            );
            if terminal_below {
                ui.spacing_mut().item_spacing.y = 0.0;
            }
            let TabStripActions {
                close_tab,
                close_sftp,
                select_tab,
                rename_request,
                rename_commit,
                duplicate_tab,
                split_tab,
                close_others,
                move_tab,
                launch_local,
                launch_session,
                open_sessions_view,
                new_session,
                save_text,
                print_text,
                open_log,
                find_in_terminal,
                toggle_broadcast,
                quit_requested,
            } = match &modern {
                Some(skin) => {
                    egui::Frame::new()
                        .fill(skin.side)
                        .inner_margin(TAB_STRIP_MARGIN)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.spacing_mut().item_spacing.x = 3.0;
                            ui.spacing_mut().interact_size.y = TAB_HEIGHT;
                            self.draw_tab_strip(ui, gradients, tab_indicators)
                        })
                        .inner
                }
                None => self.draw_tab_strip(ui, gradients, tab_indicators),
            };
            if launch_local {
                self.open_local_terminal();
            }
            if let Some(name) = launch_session {
                self.open_session_terminal(&name);
            }
            if open_sessions_view {
                self.open_section("SSH Sessions");
            }
            if new_session {
                self.open_session_wizard();
            }
            if let Some(index) = save_text {
                self.save_terminal_text(index);
            }
            if let Some(index) = print_text {
                self.print_terminal_text(index);
            }
            if let Some(path) = open_log {
                self.open_with_desktop(&path);
            }
            if find_in_terminal {
                self.terminal_view.focus_search = true;
            }
            if toggle_broadcast {
                if let TabView::Terminal(index) = self.active_tab {
                    self.toggle_split_broadcast(index);
                }
            }
            if quit_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if let Some((from, to)) = move_tab {
                self.move_terminal_tab(from, to);
            }
            if let Some((index, title)) = rename_commit {
                if let Some(tab) = self.terminal_tabs.get_mut(index) {
                    tab.custom_title = title;
                }
            }
            if let Some((index, seed)) = rename_request {
                self.terminal_view.tab_rename = Some((index, seed));
                self.terminal_view.focus_tab_rename = true;
            }
            if let Some(index) = duplicate_tab {
                self.duplicate_tab(index);
            }
            if let Some((index, preset)) = split_tab {
                if index < self.terminal_tabs.len() {
                    self.active_tab = TabView::Terminal(index);
                    self.split_into_preset(preset);
                }
            }
            if let Some(keep) = close_others {
                self.close_other_tabs(keep);
            }
            // A terminal runs straight into the strip: no divider line and no
            // gap, so the active tab's own fill is what the pane below it
            // touches. Home and the SFTP workspace keep the hairline — they
            // have no pane to meet the tab, and without it the tabs float over
            // an unbroken panel.
            let divider_stroke = ui.visuals().widgets.noninteractive.bg_stroke;
            let divider_y = ui.min_rect().bottom();
            if !terminal_below || modern.is_some() {
                ui.painter()
                    .hline(ui.max_rect().x_range(), divider_y, divider_stroke);
            }
            if gradients {
                // Out to the central panel's margin at the sides and the top, so
                // the band meets the toolbar and the window edges rather than
                // floating inside them - but stopping exactly at the divider,
                // which is where the ramp's shaded end belongs.
                let content = ui.max_rect();
                let margin = CENTRAL_PANEL_INNER_MARGIN;
                let band = egui::Rect::from_x_y_ranges(
                    content.left() - margin..=content.right() + margin,
                    content.top() - margin..=divider_y,
                );
                let visuals = ui.visuals();
                let shapes = raised_surface_shapes(
                    band,
                    egui::CornerRadius::ZERO,
                    visuals.panel_fill,
                    visuals.dark_mode,
                    GRADIENT_STRENGTH,
                    false,
                );
                ui.painter().set(strip_surface, egui::Shape::Vec(shapes));
            }
            if !terminal_below || modern.is_some() {
                ui.add_space(divider_stroke.width.max(1.0));
            }
            let page_margin = if modern.is_some() {
                CENTRAL_PANEL_INNER_MARGIN as i8
            } else {
                0
            };

            match self.active_tab {
                TabView::Sftp => {
                    egui::Frame::new()
                        .inner_margin(page_margin)
                        .show(ui, |ui| self.show_sftp_workspace(ui));
                }
                TabView::Terminal(index) if index < self.terminal_tabs.len() => {
                    // One renderer. Broadcast used to select a second one that
                    // tiled every tab, and it ignored maximize, the split
                    // fractions, the dividers, search and the focus check this
                    // path enforces — so the toolbar search box typed into
                    // every session while it was open. A broadcast is a split
                    // tab with the sessions bound into it now, which the split
                    // path already draws correctly.
                    hovered_terminal_pane = self
                        .show_terminal(ui, index)
                        .map(|pane_index| (index, pane_index));
                }
                _ => {
                    // Reassigning here is load-bearing: it is how a stale
                    // Terminal(i) index self-heals after its tab closes.
                    self.active_tab = TabView::Home;
                    eframe::egui::ScrollArea::vertical()
                        .id_salt("home-content")
                        .auto_shrink([false; 2])
                        .show(ui, |ui| self.show_home(ui));
                }
            }

            // Keep the tab content and contextual sidebar on one active-tab
            // snapshot. Apply pointer-driven changes after rendering so a
            // click cannot show one session's files beside another session.
            if close_sftp {
                self.close_sftp_tab();
                ctx.request_repaint();
            } else if let Some(index) = close_tab {
                self.close_terminal_tab(index);
                ctx.request_repaint();
            } else if let Some(tab) = select_tab {
                self.active_tab = tab;
                ctx.request_repaint();
            }
        });
        hovered_terminal_pane
    }
}
