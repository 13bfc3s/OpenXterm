//! The status bar along the bottom of the window.

use super::*;

/// The height of a line of facts under the terminal, in the modern look.
pub(super) const STATUS_ROW: f32 = 19.0;

impl NativeWorkstationApp {
    /// The status bar along the bottom of the window.
    pub(super) fn show_status_bar(&mut self, ui: &mut eframe::egui::Ui, gradients: bool) {
        use eframe::egui;
        let ctx = &ui.ctx().clone();
        let mut open_update_window = false;
        let frame = bar_frame(ctx, egui::Margin::symmetric(10, 1));
        let line = skin(ctx).is_none() || !self.host_stats_shown();
        let bar = egui::Panel::bottom("status_bar")
            .show_separator_line(line)
            // As tall as the other bars, though its rows are lower.
            .min_size(ui.spacing().interact_size.y + frame.inner_margin.sum().y)
            .frame(if line {
                line_within(frame, LINE_ABOVE)
            } else {
                frame
            });
        bar.show(ui, |ui| {
            use egui_phosphor::regular as ph;
            if let Some(skin) = skin(ui.ctx()) {
                // Facts to look up, not to read all day.
                ui.visuals_mut().override_text_color = Some(skin.weak);
                ui.spacing_mut().interact_size.y = STATUS_ROW;
            }
            Self::paint_surface(ui, gradients);
            // Right-aligned terminal/layout facts, workstation-style: UI
            // scale, then the focused pane's grid and font size. They are laid
            // out first so they keep their room; the status text gets what is
            // left and is cut short rather than drawn underneath them in a
            // narrow window.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(ui_scale_percent_label(self.prefs.ui_scale))
                    .on_hover_text("UI scale (Settings, or Ctrl+Shift+wheel)");
                if let TabView::Terminal(index) = self.active_tab {
                    if let Some(tab) = self.terminal_tabs.get(index) {
                        let (cols, rows) = tab
                            .active_terminal()
                            .and_then(|id| self.terminals.get(id))
                            .map_or((0, 0), EmbeddedTerminal::size);
                        let profile = tab.profile.as_deref();
                        let (_, font_size) = self.prefs.effective_appearance(profile);
                        ui.separator();
                        ui.label(terminal_status_summary(cols, rows, font_size))
                            .on_hover_text(
                                "Focused pane: columns\u{d7}rows and font size \
                                 (Ctrl+wheel zooms, Ctrl+0 resets)",
                            );
                    }
                }
                if self.prefs.lock_panel_resizing
                    || self.prefs.lock_ui_scale
                    || self.prefs.lock_terminal_font_zoom
                {
                    ui.separator();
                    ui.weak("layout locked")
                        .on_hover_text("One or more resize locks are enabled in Settings");
                }
                // Divides these facts from the status text to their left.
                ui.separator();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(self.model.status()).truncate());
                    ui.separator();
                    ui.add(egui::Label::new(self.model.transfer_queue_summary_label()).truncate());
                    if let Some(error) = self.model.store_error() {
                        // A short fixed label with the error on hover: the
                        // error itself (a parse position, a path) used to run
                        // the notice and the facts on the right out of the bar.
                        ui.separator();
                        let color = ui.visuals().error_fg_color;
                        ui.colored_label(color, "Saved sessions unavailable")
                            .on_hover_text(format!(
                                "The saved-sessions file could not be read. It is left as it \
                                 is, and sessions cannot be opened, added or changed until it \
                                 is fixed.\n\n{error}"
                            ));
                    }
                    if let Some(notice) = self.notices.current() {
                        ui.separator();
                        // Coloured by what it is: "Uploaded …" is not a
                        // failure and must not read as one. Cut to the room
                        // left, with the whole message on hover, so a long
                        // one cannot run under the facts on the right.
                        let text = notice.display();
                        let visuals = ui.visuals();
                        let color = match notice.severity() {
                            crate::notices::Severity::Error => visuals.error_fg_color,
                            crate::notices::Severity::Warning => visuals.warn_fg_color,
                            crate::notices::Severity::Info => visuals.text_color(),
                        };
                        ui.add(
                            egui::Label::new(egui::RichText::new(&text).color(color)).truncate(),
                        )
                        .on_hover_text(text);
                    }
                    if let Some(behind) = self.updates.update_available {
                        ui.separator();
                        let label = if behind <= 1 {
                            format!("{} Update available", ph::ARROW_CLOCKWISE)
                        } else {
                            format!("{} {behind} updates available", ph::ARROW_CLOCKWISE)
                        };
                        if ui
                            .button(label)
                            .on_hover_text("Open Help > Check for updates")
                            .clicked()
                        {
                            open_update_window = true;
                        }
                        let dismiss = ui
                            .small_button(ph::X)
                            .on_hover_text("Dismiss until the next launch");
                        accessible_name(&dismiss, "Dismiss update notice");
                        if dismiss.clicked() {
                            self.updates.update_available = None;
                        }
                    }
                });
            });
        });
        if open_update_window {
            self.open_update_window();
        }
    }
}
