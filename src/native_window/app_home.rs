//! The home tab.

use super::*;

impl NativeWorkstationApp {
    /// The Home landing page: OpenXterm branding, the two actions most people
    /// want on launch (start a local shell, recover the last session set), a
    /// filter over saved sessions, and the recently attached list.
    pub(super) fn show_home(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{Align, Layout, RichText};

        if let Some(skin) = skin(ui.ctx()) {
            return self.show_modern_home(ui, &skin);
        }
        let accent = ui.visuals().selection.bg_fill;
        let muted = ui.visuals().weak_text_color();
        let gradients = self.prefs.shaded();

        // With no tabs open, Home is the whole window, so it leads with the
        // logo; once tabs are open it is one stop among them and stays compact.
        let logo = self
            .terminal_tabs
            .is_empty()
            .then(|| self.logo_texture(ui.ctx()));
        ui.add_space(28.0);
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            if let Some(logo) = logo {
                ui.add(eframe::egui::Image::new((
                    logo.id(),
                    eframe::egui::vec2(128.0, 128.0),
                )));
                ui.add_space(8.0);
                ui.label(RichText::new("OpenXterm").size(38.0).strong().color(accent));
            } else {
                ui.label(
                    RichText::new(format!(
                        "{} OpenXterm",
                        egui_phosphor::regular::TERMINAL_WINDOW
                    ))
                    .size(38.0)
                    .strong()
                    .color(accent),
                );
            }
            ui.label(
                RichText::new(env!("CARGO_PKG_DESCRIPTION"))
                    .size(13.0)
                    .color(muted),
            );
            ui.add_space(22.0);

            // The two launch actions, side by side and centered.
            ui.horizontal(|ui| {
                // Center the pair by padding to the left of it.
                let buttons = 380.0;
                let pad = ((ui.available_width() - buttons) / 2.0).max(0.0);
                ui.add_space(pad);
                if shiny_button(
                    ui,
                    eframe::egui::Button::new(format!(
                        "{} Start local terminal",
                        egui_phosphor::regular::TERMINAL_WINDOW
                    ))
                    .min_size([184.0, 30.0].into()),
                    gradients,
                )
                .on_hover_text("Open a local shell tab (Ctrl+Shift+T)")
                .clicked()
                {
                    self.open_local_terminal();
                }
                let restorable = self.persistence.terminal_workspace.has_restore_offer();
                let count = self.persistence.terminal_workspace.restore_count();
                let label = if restorable {
                    format!(
                        "{} Recover previous sessions ({count})",
                        egui_phosphor::regular::CLOCK_COUNTER_CLOCKWISE
                    )
                } else {
                    format!(
                        "{} Recover previous sessions",
                        egui_phosphor::regular::CLOCK_COUNTER_CLOCKWISE
                    )
                };
                // `add_enabled` takes a widget, not a closure, so the raised
                // treatment needs the scope form to inherit the disabled fade.
                let response = ui
                    .add_enabled_ui(restorable, |ui| {
                        shiny_button(
                            ui,
                            eframe::egui::Button::new(label).min_size([196.0, 30.0].into()),
                            gradients,
                        )
                    })
                    .inner;
                if response
                    .on_hover_text(if restorable {
                        concat!(
                            "Reopen the terminal tabs (local shells, SSH sessions, ",
                            "SFTP terminals) that were open when OpenXterm last exited"
                        )
                    } else {
                        "No saved tabs from the last session"
                    })
                    .clicked()
                {
                    self.restore_workspace();
                }
            });
        });

        ui.add_space(26.0);

        // Recently attached sessions. Entries naming a session that no longer
        // exists are filtered out rather than rendered as dead rows.
        let known = self.model.session_names();
        let recents =
            recent_sessions_to_show(&self.prefs.recent_sessions, &known, RECENT_SESSION_LIMIT);
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            ui.label(RichText::new("Recent sessions").strong());
        });
        ui.add_space(8.0);

        if recents.is_empty() {
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.label(
                    RichText::new(if known.is_empty() {
                        "No sessions yet - use Session on the toolbar to create one."
                    } else {
                        "Nothing attached yet. Open a session and it will show up here."
                    })
                    .color(muted),
                );
            });
            return;
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        // Three columns, workstation-style, filled row-major.
        let mut reopen: Option<crate::workspace_state::TabOrigin> = None;
        // Centred under its heading. A grid lays out from the left, so it is
        // indented by half the room it left over last frame; the first frame
        // draws it at the left and the next one moves it into place.
        let width_id = ui.scope_id().with("home-recents-width");
        let last_width: Option<f32> = ui.data(|data| data.get_temp(width_id));
        let indent = last_width
            .map(|width| ((ui.available_width() - width) / 2.0).max(0.0))
            .unwrap_or(0.0);
        let grid = ui.horizontal(|ui| {
            ui.add_space(indent);
            eframe::egui::Grid::new("home-recents")
                .num_columns(3)
                .spacing([28.0, 6.0])
                .show(ui, |ui| {
                    for (index, entry) in recents.iter().enumerate() {
                        let icon = origin_icon(&entry.origin);
                        let label = recent_session_label(&entry.origin);
                        if ui
                            .link(format!("{icon} {label}"))
                            .on_hover_text(format!(
                                "Reattach - last used {}",
                                relative_time_label(entry.last_attached, now)
                            ))
                            .clicked()
                        {
                            reopen = Some(entry.origin.clone());
                        }
                        if index % 3 == 2 {
                            ui.end_row();
                        }
                    }
                })
                .response
                .rect
                .width()
        });
        let width = grid.inner;
        if last_width != Some(width) {
            ui.data_mut(|data| data.insert_temp(width_id, width));
            ui.ctx().request_repaint();
        }
        if let Some(origin) = reopen {
            self.restore_workspace_origin_in_place(origin);
        }
    }

    /// Home in the modern look: one column, with the way in at the top and the
    /// sessions used last under it.
    fn show_modern_home(&mut self, ui: &mut eframe::egui::Ui, skin: &Skin) {
        use eframe::egui::{vec2, Image, RichText, UiBuilder};
        use egui_phosphor::regular as ph;

        /// Wide enough for the two buttons side by side.
        const COLUMN: f32 = 400.0;

        let mut column = ui.available_rect_before_wrap();
        let width = COLUMN.min(column.width() - 32.0).max(0.0);
        column.min.x = (column.center().x - width / 2.0).round();
        column.max.x = column.min.x + width;
        // A little above the middle, where the eye rests; at the top once the
        // window is too low for that.
        column.min.y += (column.height() * 0.16).clamp(16.0, 120.0).round();

        let restorable = self.persistence.terminal_workspace.has_restore_offer();
        let count = self.persistence.terminal_workspace.restore_count();
        let known = self.model.session_names();
        let recents =
            recent_sessions_to_show(&self.prefs.recent_sessions, &known, RECENT_SESSION_LIMIT);
        let logo = self.logo_texture(ui.ctx());
        let mut reopen: Option<crate::workspace_state::TabOrigin> = None;
        let home = ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.add(Image::new((logo.id(), vec2(44.0, 44.0))));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add_space(2.0);
                    ui.label(RichText::new("OpenXterm").font(medium(20.0)));
                    ui.label(RichText::new(env!("CARGO_PKG_DESCRIPTION")).color(skin.weak));
                });
            });
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let size = vec2((width - 8.0) / 2.0, 32.0);
                let local =
                    primary_button(ui.ctx(), format!("{}  Local terminal", ph::TERMINAL_WINDOW));
                if ui
                    .add(local.min_size(size))
                    .on_hover_text("Open a local shell tab (Ctrl+Shift+T)")
                    .clicked()
                {
                    self.open_local_terminal();
                }
                let label = if restorable {
                    format!(
                        "{}  Restore last tabs ({count})",
                        ph::CLOCK_COUNTER_CLOCKWISE
                    )
                } else {
                    format!("{}  Restore last tabs", ph::CLOCK_COUNTER_CLOCKWISE)
                };
                let restore = eframe::egui::Button::new(label).min_size(size);
                if ui
                    .add_enabled(restorable, restore)
                    .on_hover_text(
                        "Reopen the terminal tabs (local shells, SSH sessions, SFTP terminals) \
                         that were open when OpenXterm last exited",
                    )
                    .on_disabled_hover_text("No saved tabs from the last session")
                    .clicked()
                {
                    self.restore_workspace();
                }
            });
            ui.add_space(20.0);
            ui.label(
                RichText::new("Recent sessions")
                    .font(medium(12.5))
                    .color(skin.weak),
            );
            ui.add_space(2.0);
            if recents.is_empty() {
                ui.label(if known.is_empty() {
                    "No sessions yet. Create one with Session on the toolbar."
                } else {
                    "Nothing opened yet. Sessions you open show up here."
                });
                return;
            }
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_secs())
                .unwrap_or(0);
            ui.spacing_mut().item_spacing.y = 1.0;
            for entry in &recents {
                let session = match &entry.origin {
                    crate::workspace_state::TabOrigin::Session { name } => self.model.session(name),
                    _ => None,
                };
                let tint = session.and_then(|session| session.color);
                let row = Row {
                    // As the sidebar shows it.
                    icon: session.map_or(origin_icon(&entry.origin), |session| {
                        session_kind_icon(session.kind)
                    }),
                    icon_color: tint.map_or(skin.weak, |tint| session_mark(skin, tint)),
                    text: &recent_session_label(&entry.origin),
                    note: &relative_time_label(entry.last_attached, now),
                    selected: false,
                };
                if row_button(ui, skin, &row).clicked() {
                    reopen = Some(entry.origin.clone());
                }
            }
        });
        // The page is as wide as the window, not as the column on it.
        ui.advance_cursor_after_rect(home.response.rect);
        if let Some(origin) = reopen {
            self.restore_workspace_origin_in_place(origin);
        }
    }
}

/// The icon for what a recent entry opens.
fn origin_icon(origin: &crate::workspace_state::TabOrigin) -> &'static str {
    use crate::workspace_state::TabOrigin;
    use egui_phosphor::regular as ph;

    match origin {
        TabOrigin::Local { .. } => ph::TERMINAL_WINDOW,
        TabOrigin::Sftp { .. } => ph::FOLDER_OPEN,
        TabOrigin::Session { .. } => ph::DESKTOP_TOWER,
    }
}
