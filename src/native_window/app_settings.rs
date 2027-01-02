//! The settings window and its pages.

use super::*;
use crate::controllers::settings_catalog::{self as catalog, SettingsPage};
use eframe::egui::{self, RichText, Ui};

impl NativeWorkstationApp {
    /// What the page being drawn needs to know about itself.
    pub(super) fn settings_page_context(&self) -> SettingsPageContext {
        let page = self.settings_view.page;
        SettingsPageContext {
            page,
            focus: self
                .settings_view
                .focus
                .filter(|entry| entry.page == page)
                .map(|entry| entry.label),
        }
    }

    /// "Apply this scale?" while a scale is on trial: Yes keeps it, No puts
    /// the old one back. Drawn in the Settings window, where the slider was.
    fn show_scale_trial(&mut self, ctx: &eframe::egui::Context) {
        let Some(trial) = self.settings_view.scale_trial else {
            return;
        };
        let now = ctx.input(|input| input.time);
        let mut answer = None;
        eframe::egui::Window::new("Apply this scale?")
            .collapsible(false)
            .resizable(false)
            .anchor(eframe::egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(crate::controllers::scale_trial::prompt(&trial, now));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(primary_button(ui.ctx(), "Yes, keep it")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button("No").clicked() {
                        answer = Some(false);
                    }
                });
            });
        match answer {
            Some(true) => {
                self.settings_view.scale_trial = None;
                self.model.status = format!("Interface scale set to {:.0}%", trial.trial * 100.0);
                let _ = self.prefs.save();
            }
            Some(false) => self.revert_scale_trial(),
            None => {}
        }
    }

    /// Put back the scale from before the trial.
    pub(super) fn revert_scale_trial(&mut self) {
        if let Some(trial) = self.settings_view.scale_trial.take() {
            self.prefs.ui_scale = trial.previous;
            self.model.status =
                format!("Interface scale put back to {:.0}%", trial.previous * 100.0);
        }
    }

    /// The Settings window: the pages down the left, the one being read beside
    /// them.
    ///
    /// The search box is the way in that does not require knowing the layout:
    /// it searches every setting on every page - their names, their
    /// descriptions, the words people actually use for them, and the keyboard
    /// gestures that do the same thing. Its results take the page's place while
    /// there is something in the box, and choosing one opens that setting's page
    /// with its row outlined.
    pub(super) fn show_settings(&mut self, ui: &mut Ui) {
        use crate::controllers::settings_layout as layout;

        settings_style(ui);
        self.show_scale_trial(ui.ctx());

        let named = layout::nav_shows_names(ui.available_width());
        let (nav_width, nav_margin) = if named {
            (layout::FULL_NAV_WIDTH, 10.0)
        } else {
            (layout::ICON_NAV_WIDTH, 6.0)
        };
        egui::Panel::left("settings-pages")
            .exact_size(nav_width)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(nav_fill(ui.ctx(), ui.visuals()))
                    .inner_margin(nav_margin),
            )
            .show(ui, |ui| {
                if named {
                    self.settings_search_field(ui);
                    ui.add_space(8.0);
                }
                self.settings_page_list(ui, named);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: if named { 22 } else { 12 },
                right: 6,
                top: 14,
                bottom: 0,
            }))
            .show(ui, |ui| {
                if !named {
                    self.settings_search_field(ui);
                    ui.add_space(8.0);
                }
                let searching = !self.settings_view.query.trim().is_empty();
                // A page keeps its own place, and the results always start at
                // the top.
                let scroll_id = if searching {
                    ("settings-results", SettingsPage::General)
                } else {
                    ("settings-page", self.settings_view.page)
                };
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .id_salt(scroll_id)
                    .show(ui, |ui| {
                        ui.set_max_width(layout::page_width(ui.available_width() - 8.0));
                        if searching {
                            self.settings_results(ui);
                        } else {
                            self.settings_page(ui);
                        }
                        ui.add_space(8.0);
                    });
            });
    }

    /// The pages, in order, with the open one marked.
    fn settings_page_list(&mut self, ui: &mut Ui, named: bool) {
        ui.spacing_mut().item_spacing.y = 2.0;
        // With results on show no page is being read, so none is marked.
        let searching = !self.settings_view.query.trim().is_empty();
        for page in SettingsPage::ALL {
            let selected = !searching && self.settings_view.page == page;
            let icon = settings_page_icon(page);
            if nav_item(ui, icon, page.label(), selected, named).clicked() && !selected {
                self.settings_view.page = page;
                // A page change is a new question, so the previous answer's
                // outline and the search that led there go with it.
                self.settings_view.focus = None;
                self.settings_view.query.clear();
                self.settings_view.result = None;
            }
        }
    }

    /// The open page: its name, what it covers, and its groups.
    fn settings_page(&mut self, ui: &mut Ui) {
        let page = self.settings_view.page;
        ui.label(match skin(ui.ctx()) {
            Some(_) => RichText::new(page.label()).font(medium(19.0)),
            None => RichText::new(page.label()).size(20.0).strong(),
        });
        ui.label(RichText::new(page.summary()).weak());
        ui.add_space(16.0);
        let dirty = match page {
            SettingsPage::General => self.settings_general(ui),
            SettingsPage::Appearance => self.settings_appearance(ui),
            SettingsPage::Terminal => self.settings_terminal(ui),
            SettingsPage::Clipboard => self.settings_clipboard(ui),
            SettingsPage::Logging => self.settings_logging(ui),
            SettingsPage::Snippets => self.settings_snippets(ui),
        };
        if dirty {
            let _ = self.prefs.save();
        }
    }

    /// The search box, and the keys that work from it: Up and Down walk the
    /// results, and Enter opens the one reached (or the first), so a setting is
    /// found without the mouse.
    fn settings_search_field(&mut self, ui: &mut Ui) {
        let field = ui.add(
            egui::TextEdit::singleline(&mut self.settings_view.query)
                .hint_text(format!(
                    "{}  Search settings",
                    egui_phosphor::regular::MAGNIFYING_GLASS
                ))
                .margin(egui::vec2(8.0, 6.0))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.settings_view.focus_search) {
            field.request_focus();
        }
        if field.changed() {
            self.settings_view.result = None;
        }
        let shown = catalog::search(&self.settings_view.query)
            .len()
            .min(catalog::MAX_VISIBLE_RESULTS);
        if field.has_focus() {
            let (down, up) = ui.input_mut(|input| {
                (
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                )
            });
            for (pressed, is_down) in [(down, true), (up, false)] {
                if pressed && shown > 0 {
                    self.settings_view.result = crate::controllers::dialog_focus::result_step(
                        self.settings_view.result,
                        is_down,
                        shown,
                    );
                }
            }
        }
        if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            let hits = catalog::search(&self.settings_view.query);
            let reached = self.settings_view.result.unwrap_or(0);
            if let Some(entry) = hits.get(reached).copied() {
                self.open_setting(ui.ctx(), entry);
            }
        }
    }

    /// Show the page `entry` is on, with its row outlined and in view.
    pub(super) fn open_setting(
        &mut self,
        ctx: &egui::Context,
        entry: &'static catalog::SettingEntry,
    ) {
        self.settings_view.page = entry.page;
        self.settings_view.focus = Some(entry);
        // The search has done its job, so it gets out of the way.
        self.settings_view.query.clear();
        self.settings_view.result = None;
        ctx.data_mut(|data| data.insert_temp(settings_jump_id(), true));
        ctx.request_repaint();
    }

    /// What the search found, in the page's place.
    fn settings_results(&mut self, ui: &mut Ui) {
        let query = self.settings_view.query.trim().to_string();
        let hits = catalog::search(&query);
        ui.label(match skin(ui.ctx()) {
            Some(_) => RichText::new("Search results").font(medium(19.0)),
            None => RichText::new("Search results").size(20.0).strong(),
        });
        if hits.is_empty() {
            ui.label(
                RichText::new(format!(
                    "Nothing matches \u{201c}{query}\u{201d}. Try a word from the setting, or \
                     the keys it changes."
                ))
                .weak(),
            );
            return;
        }
        let shown = hits.len().min(catalog::MAX_VISIBLE_RESULTS);
        let more = hits.len() - shown;
        ui.label(
            RichText::new(match (hits.len(), more) {
                (1, _) => "1 setting".to_string(),
                (all, 0) => format!("{all} settings"),
                (all, _) => format!("The first {shown} of {all}. Add a word to narrow it."),
            })
            .weak(),
        );
        ui.add_space(12.0);
        let mut chosen = None;
        for (index, entry) in hits[..shown].iter().enumerate() {
            if settings_result_ui(ui, entry, self.settings_view.result == Some(index)).clicked() {
                chosen = Some(*entry);
            }
        }
        if let Some(entry) = chosen {
            self.open_setting(ui.ctx(), entry);
        }
    }

    pub(super) fn settings_general(&mut self, ui: &mut Ui) -> bool {
        let ctx = self.settings_page_context();
        let mut dirty = false;
        settings_group(ui, ctx, "Window", |ui| {
            setting_row(ui, ctx, "UI scale", |ui| {
                dirty |= self.settings_scale_control(ui)
            });
            dirty |= toggle_row(
                ui,
                ctx,
                "Use native Wayland",
                &mut self.prefs.native_wayland,
            );
        });
        settings_group(ui, ctx, "Starting and quitting", |ui| {
            dirty |= toggle_row(
                ui,
                ctx,
                "Check for updates on launch",
                &mut self.prefs.check_updates_on_launch,
            );
            dirty |= toggle_row(
                ui,
                ctx,
                "Ask before quitting while connected",
                &mut self.prefs.confirm_quit,
            );
        });
        settings_group(ui, ctx, "Remote files pane", |ui| {
            dirty |= toggle_row(
                ui,
                ctx,
                "Show on connect",
                &mut self.prefs.sftp_pane_on_connect,
            );
            dirty |= toggle_row(
                ui,
                ctx,
                "Follow the terminal automatically",
                &mut self.prefs.sftp_auto_follow,
            );
            dirty |= toggle_row(
                ui,
                ctx,
                "Open folders with a single click",
                &mut self.prefs.sidebar_single_click_open,
            );
            let transfers = "Transfers at once per session";
            setting_row(ui, ctx, transfers, |ui| {
                dirty |= stepper_ui(
                    ui,
                    transfers,
                    &mut self.prefs.max_transfers_per_session,
                    1..=crate::controllers::transfer_slots::MAX_PER_SESSION,
                    1.0,
                    "",
                )
            });
        });
        settings_group(ui, ctx, "Resize locks", |ui| {
            dirty |= toggle_row(
                ui,
                ctx,
                "Lock panel dividers",
                &mut self.prefs.lock_panel_resizing,
            );
            dirty |= toggle_row(ui, ctx, "Lock UI scale", &mut self.prefs.lock_ui_scale);
            dirty |= toggle_row(
                ui,
                ctx,
                "Lock terminal font zoom",
                &mut self.prefs.lock_terminal_font_zoom,
            );
        });
        settings_group(ui, ctx, "Configuration files", |ui| {
            // Copied rather than retyped: these are the two files anyone asking
            // where their settings went needs.
            let mut file_row = |ui: &mut Ui, label: &'static str, path: &std::path::Path| {
                let path = path.display().to_string();
                let options = RowOptions {
                    detail: Some(RowDetail::Path(&path)),
                    ..RowOptions::default()
                };
                setting_row_with(ui, ctx, label, options, |ui| {
                    if ui.button("Copy path").clicked() {
                        copy_text(ui.ctx(), path.clone());
                        self.notices.info("path copied to the clipboard");
                    }
                });
            };
            if let Some(path) = crate::ui_prefs::default_prefs_path() {
                file_row(ui, "Preferences file", &path);
            }
            if let Ok(path) = crate::session_store::default_sessions_path() {
                file_row(ui, "Saved sessions file", &path);
            }
        });
        dirty
    }

    /// The scale slider. Returns whether a preference changed for good: a new
    /// scale is only on trial until its question is answered.
    fn settings_scale_control(&mut self, ui: &mut Ui) -> bool {
        let mut dirty = false;
        // Before the slider, so it does not move when this comes and goes.
        if self.prefs.ui_scale != 1.0 && ui.button("Reset").clicked() {
            self.settings_view.scale_trial = None;
            self.prefs.ui_scale = 1.0;
            dirty = true;
        }
        let mut percent = self
            .settings_view
            .scale_drag
            .unwrap_or((self.prefs.ui_scale * 100.0).round());
        let slider = ui.add(
            egui::Slider::new(
                &mut percent,
                (crate::ui_prefs::MIN_UI_SCALE * 100.0)..=(crate::ui_prefs::MAX_UI_SCALE * 100.0),
            )
            .step_by(5.0)
            .suffix("%"),
        );
        // While dragging only the number moves: rescaling under the pointer is
        // what made the window jump. Letting go (or a typed value) tries the
        // scale and asks whether to keep it.
        if slider.dragged() && !slider.drag_stopped() {
            self.settings_view.scale_drag = Some(percent);
        }
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            self.settings_view.scale_drag = None;
            let chosen = crate::ui_prefs::clamp_ui_scale(percent / 100.0);
            let now = ui.input(|input| input.time);
            let previous = self.settings_view.scale_trial;
            match crate::controllers::scale_trial::start(self.prefs.ui_scale, chosen, previous, now)
            {
                Some(trial) => {
                    self.prefs.ui_scale = trial.trial;
                    self.settings_view.scale_trial = Some(trial);
                }
                None => {
                    // Back where it started: nothing to ask.
                    if let Some(trial) = previous {
                        self.prefs.ui_scale = trial.previous;
                    }
                    self.settings_view.scale_trial = None;
                }
            }
        }
        dirty
    }

    pub(super) fn settings_appearance(&mut self, ui: &mut Ui) -> bool {
        let ctx = self.settings_page_context();
        let mut dirty = false;
        settings_group(ui, ctx, "Colors", |ui| {
            dirty |= self.settings_window_schemes(ui, ctx);
            setting_row(ui, ctx, "Accent color", |ui| {
                dirty |= self.settings_accent_control(ui)
            });
            dirty |= toggle_row(ui, ctx, "Legacy look", &mut self.prefs.legacy_look);
            let shading = RowOptions {
                disabled: !self.prefs.legacy_look,
                ..Default::default()
            };
            dirty |= toggle_row_with(
                ui,
                ctx,
                "Gradients and highlights",
                shading,
                &mut self.prefs.gradients,
            );
        });
        settings_group(ui, ctx, "Layout", |ui| {
            let mut shown = !self.prefs.sidebar_collapsed;
            if toggle_row(ui, ctx, "Show the contextual sidebar", &mut shown) {
                self.prefs.sidebar_collapsed = !shown;
                dirty = true;
            }
        });
        settings_group(ui, ctx, "Your window schemes", |ui| {
            self.show_ui_theme_editor(ui, ctx)
        });
        dirty
    }

    /// The window scheme in use, and the gallery to change it from. Returns
    /// whether a preference changed.
    fn settings_window_schemes(&mut self, ui: &mut Ui, ctx: SettingsPageContext) -> bool {
        use crate::controllers::theme_palette;

        let system_dark = self.render.system_dark;
        // The gallery's own key: the built-in's on-disk name, or the custom
        // scheme's name. A stale custom selection falls through to the built-in
        // it is already falling back to, so the card that is outlined is the
        // scheme actually on screen.
        let selected_key = self
            .prefs
            .ui_theme_custom
            .as_deref()
            .filter(|name| self.prefs.custom_ui_themes.iter().any(|t| t.name == *name))
            .map(|name| format!("{CUSTOM_SCHEME_KEY_PREFIX}{name}"))
            .unwrap_or_else(|| self.prefs.ui_theme.stored_name().to_string());
        let cards = ui_theme_cards(&self.prefs, system_dark);
        let palette = match resolve_ui_scheme(&self.prefs) {
            ResolvedUiScheme::Builtin(theme) => {
                chrome_palette_in(self.prefs.look(), theme, system_dark)
            }
            ResolvedUiScheme::Custom(cfg) => theme_palette::ChromePalette::from_config(&cfg),
        };
        setting_row(ui, ctx, "Window color scheme", |ui| {
            swatches_ui(ui, &palette.swatches());
            let name = cards
                .iter()
                .find(|card| card.key == selected_key)
                .map_or("Choose", |card| card.label.as_str());
            let drawer = SettingsDrawer::WindowSchemes;
            drawer_button(ui, &mut self.settings_view.drawer, drawer, name);
        });
        if self.settings_view.drawer != Some(SettingsDrawer::WindowSchemes) {
            return false;
        }
        setting_body(ui, |ui| {
            let picked = theme_gallery_ui(
                ui,
                &cards,
                Some(selected_key.as_str()),
                &mut self.settings_view.ui_theme_query,
                &mut self.settings_view.ui_theme_tone,
                "scheme",
                ThemeCardKind::Chrome,
            );
            // What the scheme on screen actually reads like. A palette built or
            // imported by eye gives no way to know its text landed at 2.4:1.
            chrome_contrast_ui(ui, "Text contrast", &palette);
            let Some(key) = picked else {
                return false;
            };
            match key.strip_prefix(CUSTOM_SCHEME_KEY_PREFIX) {
                Some(name) => self.prefs.ui_theme_custom = Some(name.to_string()),
                None => {
                    self.prefs.ui_theme = crate::ui_prefs::UiTheme::from_stored_name(&key);
                    self.prefs.ui_theme_custom = None;
                }
            }
            true
        })
    }

    /// The scheme's own accent, or the one replacing it. Returns whether it
    /// changed.
    fn settings_accent_control(&mut self, ui: &mut Ui) -> bool {
        let scheme_accent = match resolve_ui_scheme(&self.prefs) {
            ResolvedUiScheme::Builtin(theme) => {
                chrome_palette_in(self.prefs.look(), theme, self.render.system_dark).accent
            }
            ResolvedUiScheme::Custom(cfg) => cfg.accent,
        };
        match self.prefs.ui_accent.as_mut() {
            Some(accent) => {
                let mut dirty = false;
                if ui
                    .button("Use the scheme's")
                    .on_hover_text("Back to the accent the selected scheme comes with.")
                    .clicked()
                {
                    self.prefs.ui_accent = None;
                    return true;
                }
                dirty |= ui.color_edit_button_srgb(accent).changed();
                dirty
            }
            None => {
                // Read-only: the scheme's accent is the scheme's, and editing
                // it in place would silently create an override the user did
                // not ask for.
                swatches_ui(ui, &[scheme_accent, scheme_accent]);
                let change = ui.button("Change\u{2026}").on_hover_text(
                    "Keeps the scheme and replaces only its highlight color. The \
                     pressed-button fill follows it.",
                );
                if change.clicked() {
                    // Seeded from the scheme's accent, so the picker opens on
                    // the color being replaced rather than on black.
                    self.prefs.ui_accent = Some(scheme_accent);
                }
                change.clicked()
            }
        }
    }

    pub(super) fn settings_terminal(&mut self, ui: &mut Ui) -> bool {
        let ctx = self.settings_page_context();
        let mut dirty = false;
        settings_group(ui, ctx, "Text and colors", |ui| {
            dirty |= self.settings_terminal_text_colors(ui, ctx)
        });
        settings_group(ui, ctx, "Behavior", |ui| {
            dirty |= self.settings_terminal_behavior(ui, ctx)
        });
        settings_group(ui, ctx, "Terminal profiles", |ui| {
            self.settings_terminal_profiles(ui, ctx)
        });
        settings_group(ui, ctx, "Your terminal schemes", |ui| {
            self.show_theme_editor(ui, ctx);
            self.show_scheme_transfer(ui, ctx);
        });
        dirty
    }

    pub(super) fn settings_clipboard(&mut self, ui: &mut Ui) -> bool {
        use crate::ui_prefs::{ClipboardChord, MousePaste, Osc52Policy};

        let ctx = self.settings_page_context();
        let mut dirty = false;
        settings_group(ui, ctx, "Copy and paste", |ui| {
            dirty |= toggle_row(ui, ctx, "Copy on select", &mut self.prefs.copy_on_select);
            dirty |= toggle_row(ui, ctx, "Paste safety", &mut self.prefs.confirm_risky_paste);
            // Whichever chord is bound to the clipboard, the other half of the
            // pair reaches the shell as its control byte - so Ctrl+C can always
            // either copy or interrupt, never neither.
            dirty |= choice_row(
                ui,
                ctx,
                "Copy shortcut",
                &mut self.prefs.copy_chord,
                &ClipboardChord::ALL,
                ClipboardChord::copy_label,
            );
            dirty |= choice_row(
                ui,
                ctx,
                "Paste shortcut",
                &mut self.prefs.paste_chord,
                &ClipboardChord::ALL,
                ClipboardChord::paste_label,
            );
            dirty |= choice_row(
                ui,
                ctx,
                "Mouse paste",
                &mut self.prefs.mouse_paste,
                &MousePaste::ALL,
                MousePaste::label,
            );
        });
        settings_group(ui, ctx, "Terminal applications", |ui| {
            dirty |= choice_row(
                ui,
                ctx,
                "Remote clipboard",
                &mut self.prefs.osc52_policy,
                &Osc52Policy::ALL,
                Osc52Policy::label,
            );
        });
        dirty
    }

    pub(super) fn settings_logging(&mut self, ui: &mut Ui) -> bool {
        let ctx = self.settings_page_context();
        let mut dirty = false;
        let mut open_log_folder = None;
        settings_group(ui, ctx, "Session history on disk", |ui| {
            dirty |= toggle_row(
                ui,
                ctx,
                "Save history",
                &mut self.prefs.save_history_to_disk,
            );

            // The folder is named whether or not one was typed: knowing where
            // the output lands is the point of the setting.
            let problem = crate::ui_prefs::output_dir_problem(&self.prefs.output_dir);
            let folder = self.prefs.history_dir();
            let resolved = folder.as_ref().map_or_else(
                || "unavailable: no config directory".to_string(),
                |dir| format!("Logs: {}", dir.display()),
            );
            let options = RowOptions {
                detail: Some(match &problem {
                    Some(problem) => RowDetail::Problem(problem),
                    None => RowDetail::Path(&resolved),
                }),
                ..RowOptions::default()
            };
            setting_row_with(ui, ctx, "Storage folder", options, |ui| {
                dirty |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.prefs.output_dir)
                            .hint_text("default location")
                            .margin(egui::vec2(8.0, 5.0))
                            .desired_width(190.0),
                    )
                    .on_hover_text(
                        "An absolute path, or one starting with '~/'. Leave it empty for the \
                         default. Save terminal text writes here too, or to your home folder \
                         when this is empty.",
                    )
                    .changed();
                let folder = folder.filter(|dir| dir.is_dir());
                if ui
                    .add_enabled(folder.is_some(), egui::Button::new("Open"))
                    .on_hover_text("Show the folder in the file manager")
                    .on_disabled_hover_text("Created when the first session is logged")
                    .clicked()
                {
                    open_log_folder = folder;
                }
            });

            let unlimited = self.prefs.history_mode == crate::ui_prefs::HistoryMode::Unlimited;
            let options = RowOptions {
                detail: unlimited.then_some(RowDetail::Text(
                    "Keeps everything, so the files never stop growing.",
                )),
                disabled: !self.prefs.save_history_to_disk,
            };
            setting_row_with(ui, ctx, "Retention", options, |ui| {
                dirty |= self.settings_retention_control(ui)
            });
        });
        if let Some(folder) = open_log_folder {
            self.open_with_desktop(&folder);
        }
        dirty
    }

    /// How a log is bounded, and by how much. Returns whether it changed.
    fn settings_retention_control(&mut self, ui: &mut Ui) -> bool {
        use crate::terminal_history::{MAX_HISTORY_LINES, MIN_HISTORY_LINES};
        use crate::ui_prefs::{HistoryMode, HistorySizeUnit};

        let mut dirty = false;
        match self.prefs.history_mode {
            HistoryMode::Lines => {
                dirty |= stepper_ui(
                    ui,
                    "Lines kept",
                    &mut self.prefs.history_lines,
                    MIN_HISTORY_LINES..=MAX_HISTORY_LINES,
                    1000.0,
                    "",
                );
            }
            HistoryMode::Size => {
                dirty |= stepper_ui(
                    ui,
                    "Size kept",
                    &mut self.prefs.history_size_value,
                    1.0..=100_000.0,
                    1.0,
                    "",
                );
                ui.spacing_mut().combo_width = 60.0;
                dirty |= choice_ui(
                    ui,
                    "Size unit",
                    &mut self.prefs.history_size_unit,
                    &HistorySizeUnit::ALL,
                    HistorySizeUnit::label,
                );
            }
            HistoryMode::Unlimited => {}
        }
        ui.spacing_mut().combo_width = 100.0;
        dirty |= choice_ui(
            ui,
            "Retention",
            &mut self.prefs.history_mode,
            &HistoryMode::ALL,
            HistoryMode::label,
        );
        dirty
    }

    pub(super) fn settings_snippets(&mut self, ui: &mut Ui) -> bool {
        let ctx = self.settings_page_context();
        settings_group(ui, ctx, "Your snippets", |ui| self.snippets_editor(ui, ctx));
        // The editor saves what it changes as it changes it.
        false
    }

    /// The saved snippets, and the form for a new one.
    fn snippets_editor(&mut self, ui: &mut Ui, ctx: SettingsPageContext) {
        setting_row(ui, ctx, "Saved snippets", |ui| {
            let drawer = SettingsDrawer::SnippetForm;
            drawer_button(ui, &mut self.settings_view.drawer, drawer, "New snippet");
        });
        if self.settings_view.drawer == Some(SettingsDrawer::SnippetForm) {
            setting_body(ui, |ui| self.snippet_form(ui));
        }
        let mut remove: Option<usize> = None;
        for (index, snippet) in self.prefs.snippets.iter().enumerate() {
            let command = snippet.command.replace(['\r', '\n'], " ");
            item_row(
                ui,
                &snippet.name,
                |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(command).small().monospace().weak())
                            .truncate(),
                    );
                },
                |ui| {
                    if ui.button("Remove").clicked() {
                        remove = Some(index);
                    }
                    ui.label(
                        RichText::new(if snippet.auto_run {
                            "Runs at once"
                        } else {
                            "Edit first"
                        })
                        .small()
                        .weak(),
                    );
                },
            );
        }
        if let Some(index) = remove {
            self.prefs.snippets.remove(index);
            let _ = self.prefs.save();
        }
    }

    fn snippet_form(&mut self, ui: &mut Ui) {
        settings_form(ui, "snippet-form", |ui| {
            ui.label("Name");
            form_field(ui, &mut self.settings_view.snippet_form.name, "");
            ui.end_row();
            ui.label("Command");
            form_field(ui, &mut self.settings_view.snippet_form.command, "");
            ui.end_row();
            ui.label("Auto-run");
            ui.horizontal(|ui| {
                toggle_ui(
                    ui,
                    &mut self.settings_view.snippet_form.auto_run,
                    "Auto-run",
                );
                ui.label(RichText::new("Run it at once, without waiting for Enter").weak());
            });
            ui.end_row();
        });
        ui.add_space(6.0);
        if ui.button("Add snippet").clicked() {
            let name = self.settings_view.snippet_form.name.trim().to_string();
            if name.is_empty() {
                self.notices.error("snippet name is required".to_string());
            } else if self.settings_view.snippet_form.command.trim().is_empty() {
                self.notices
                    .error("snippet command is required".to_string());
            } else if self.prefs.snippet(&name).is_some() {
                self.notices
                    .error(format!("a snippet named '{name}' already exists"));
            } else {
                let mut snippet = std::mem::take(&mut self.settings_view.snippet_form);
                snippet.name = name;
                self.prefs.snippets.push(snippet);
                self.settings_view.drawer = None;
                let _ = self.prefs.save();
                self.notices.acknowledge_all();
            }
        }
    }

    /// The terminal scheme and its gallery, the font and its size. Returns
    /// whether a preference changed.
    fn settings_terminal_text_colors(&mut self, ui: &mut Ui, ctx: SettingsPageContext) -> bool {
        let mut dirty = false;
        let cards = terminal_scheme_cards(&self.prefs);
        let custom: Vec<crate::term_render::TermTheme> = self
            .prefs
            .custom_themes
            .iter()
            .map(crate::ui_prefs::CustomThemeConfig::to_theme)
            .collect();
        let theme = crate::term_render::theme_by_name(&self.prefs.terminal_theme, &custom);
        let rgb = |color: egui::Color32| [color.r(), color.g(), color.b()];
        setting_row(ui, ctx, "Terminal color scheme", |ui| {
            let mut colors = vec![rgb(theme.background), rgb(theme.foreground)];
            colors.extend(theme.ansi[1..7].iter().map(|color| rgb(*color)));
            swatches_ui(ui, &colors);
            let drawer = SettingsDrawer::TerminalSchemes;
            drawer_button(ui, &mut self.settings_view.drawer, drawer, &theme.name);
        });
        if self.settings_view.drawer == Some(SettingsDrawer::TerminalSchemes) {
            setting_body(ui, |ui| {
                let picked = theme_gallery_ui(
                    ui,
                    &cards,
                    Some(self.prefs.terminal_theme.as_str()),
                    &mut self.settings_view.term_theme_query,
                    &mut self.settings_view.term_theme_tone,
                    "scheme",
                    ThemeCardKind::Terminal,
                );
                if let Some(key) = picked {
                    self.prefs.terminal_theme = key;
                    dirty = true;
                }
                // What the selected scheme reads like, and which of its slots
                // will disappear into its own background. A vanished prompt is
                // how users describe that second one, and nothing before this
                // said it.
                let report = crate::controllers::theme_palette::terminal_contrast(
                    rgb(theme.background),
                    rgb(theme.foreground),
                    &theme.ansi.map(rgb),
                );
                terminal_contrast_ui(ui, &report, "");
            });
        }

        let fonts = &self.render.available_fonts;
        let options = RowOptions {
            detail: fonts
                .is_empty()
                .then_some(RowDetail::Text("No other monospace fonts were found.")),
            ..RowOptions::default()
        };
        setting_row_with(ui, ctx, "Font", options, |ui| {
            let chosen = self.prefs.terminal_font_family.clone();
            let mut names = vec!["Default (bundled)"];
            names.extend(fonts.iter().map(|font| font.name.as_str()));
            let at = match &chosen {
                None => Some(0),
                Some(name) => fonts
                    .iter()
                    .position(|font| &font.name == name)
                    .map(|at| at + 1),
            };
            let shown = chosen.as_deref().unwrap_or(names[0]);
            if let Some(picked) = pick_ui(ui, "Font", shown, &names, at) {
                self.prefs.terminal_font_family =
                    picked.checked_sub(1).map(|at| fonts[at].name.clone());
                dirty = true;
            }
        });
        setting_row(ui, ctx, "Font size", |ui| {
            let normal = crate::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE;
            if self.prefs.font_size != normal
                && ui
                    .button("Reset")
                    .on_hover_text(format!("Back to {normal:.0} pt (Ctrl+0)"))
                    .clicked()
            {
                self.prefs.font_size = normal;
                dirty = true;
            }
            dirty |= stepper_ui(
                ui,
                "Font size",
                &mut self.prefs.font_size,
                8.0..=32.0,
                1.0,
                " pt",
            );
        });
        dirty
    }

    /// Terminal profiles: the list, and the form for a new one.
    fn settings_terminal_profiles(&mut self, ui: &mut Ui, ctx: SettingsPageContext) {
        setting_row(ui, ctx, "Saved profiles", |ui| {
            let drawer = SettingsDrawer::ProfileForm;
            drawer_button(ui, &mut self.settings_view.drawer, drawer, "New profile");
        });
        if self.settings_view.drawer == Some(SettingsDrawer::ProfileForm) {
            setting_body(ui, |ui| self.profile_form(ui));
        }
        let mut remove: Option<usize> = None;
        for (index, profile) in self.prefs.terminal_profiles.iter().enumerate() {
            item_row(
                ui,
                &profile.name,
                |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(profile.summary()).small().weak())
                            .truncate(),
                    );
                },
                |ui| {
                    if ui.button("Remove").clicked() {
                        remove = Some(index);
                    }
                },
            );
        }
        if let Some(index) = remove {
            let removed = self.prefs.terminal_profiles.remove(index);
            if self.settings_view.selected_profile.as_deref() == Some(&removed.name) {
                self.settings_view.selected_profile = None;
            }
            let _ = self.prefs.save();
        }
    }

    fn profile_form(&mut self, ui: &mut Ui) {
        let mut schemes: Vec<String> = vec!["Normal settings".to_string()];
        schemes.extend(
            crate::term_render::builtin_themes()
                .iter()
                .map(|theme| theme.name.to_string()),
        );
        schemes.extend(self.prefs.custom_themes.iter().map(|t| t.name.clone()));
        let mut families: Vec<String> = vec!["Normal settings".to_string()];
        families.extend(
            self.render
                .available_fonts
                .iter()
                .map(|font| font.name.clone()),
        );
        let form = &mut self.settings_view.profile_form;
        // The first choice in each list is "not set".
        let pick = |ui: &mut Ui, label: &str, names: &[String], value: &mut Option<String>| {
            let at = match value.as_ref() {
                None => Some(0),
                Some(value) => names.iter().skip(1).position(|n| n == value).map(|i| i + 1),
            };
            let shown = value.clone().unwrap_or_else(|| names[0].clone());
            if let Some(picked) = pick_ui(ui, label, &shown, names, at) {
                *value = (picked > 0).then(|| names[picked].clone());
            }
        };
        let optional_text = |ui: &mut Ui, value: &mut Option<String>, hint: &str| {
            let mut text = value.clone().unwrap_or_default();
            if form_field(ui, &mut text, hint).changed() {
                *value = (!text.trim().is_empty()).then_some(text);
            }
        };
        settings_form(ui, "terminal-profile-form", |ui| {
            ui.label("Name");
            form_field(ui, &mut form.name, "");
            ui.end_row();
            ui.label("Shell");
            optional_text(ui, &mut form.shell, "your normal shell");
            ui.end_row();
            ui.label("Color scheme");
            pick(ui, "Profile color scheme", &schemes, &mut form.theme);
            ui.end_row();
            ui.label("Font");
            pick(ui, "Profile font", &families, &mut form.font_family);
            ui.end_row();
            ui.label("Font size");
            let mut size = form
                .font_size
                .map(|size| format!("{size:.0}"))
                .unwrap_or_default();
            if form_field(ui, &mut size, "normal size").changed() {
                form.font_size = size.trim().parse::<f32>().ok();
            }
            ui.end_row();
            ui.label("Folder");
            optional_text(ui, &mut form.working_directory, "~/src/project");
            ui.end_row();
        });
        ui.add_space(6.0);
        if ui.button("Add profile").clicked() {
            let name = self.settings_view.profile_form.name.trim().to_string();
            if name.is_empty() {
                self.notices.error("profile name is required".to_string());
            } else if self.prefs.profile(&name).is_some() {
                self.notices
                    .error(format!("a profile named '{name}' already exists"));
            } else {
                let mut profile = std::mem::take(&mut self.settings_view.profile_form);
                profile.name = name;
                self.prefs.terminal_profiles.push(profile);
                self.settings_view.drawer = None;
                let _ = self.prefs.save();
                self.notices.acknowledge_all();
            }
        }
    }

    /// Scrollback, bell, links and the other terminal behaviors. Returns
    /// whether a preference changed.
    fn settings_terminal_behavior(&mut self, ui: &mut Ui, ctx: SettingsPageContext) -> bool {
        use crate::ui_prefs::{ReduceMotion, TerminalBell};

        let mut dirty = false;
        let options = RowOptions {
            detail: self.why_shells_are_not_saved().map(RowDetail::Problem),
            disabled: !crate::persistent_shell::SUPPORTED,
        };
        if toggle_row_with(
            ui,
            ctx,
            "Persistent local shells",
            options,
            &mut self.prefs.persistent_local_shells,
        ) {
            dirty = true;
            if self.prefs.persistent_local_shells {
                self.ask_for_recovery_key();
            }
        }
        setting_row(ui, ctx, "Scrollback", |ui| {
            if stepper_ui(
                ui,
                "Scrollback",
                &mut self.prefs.scrollback_limit,
                crate::term_screen::MIN_SCROLLBACK..=crate::term_screen::MAX_SCROLLBACK,
                500.0,
                " lines",
            ) {
                // Applied to every open pane at once, so the change takes
                // effect without a respawn.
                let limit = self.prefs.scrollback_limit;
                for (_, pane) in self.terminals.iter_mut() {
                    pane.set_scrollback_limit(limit);
                }
                dirty = true;
            }
        });
        dirty |= choice_row(
            ui,
            ctx,
            "Bell",
            &mut self.prefs.terminal_bell,
            &TerminalBell::ALL,
            TerminalBell::label,
        );
        // "As the desktop" says nothing about what that comes to.
        let desktop = (self.prefs.reduce_motion == ReduceMotion::System).then_some(
            match self.render.desktop_reduces_motion {
                Some(true) => "Desktop: on",
                Some(false) => "Desktop: off",
                None => "Desktop setting not readable: off",
            },
        );
        setting_row(ui, ctx, "Reduce motion", |ui| {
            if let Some(desktop) = desktop {
                ui.label(RichText::new(desktop).small().weak());
            }
            dirty |= choice_ui(
                ui,
                "Reduce motion",
                &mut self.prefs.reduce_motion,
                &ReduceMotion::ALL,
                ReduceMotion::label,
            );
        });
        dirty |= toggle_row(
            ui,
            ctx,
            "Output highlighting",
            &mut self.prefs.highlight_output,
        );
        dirty |= toggle_row(
            ui,
            ctx,
            "Ask before opening links",
            &mut self.prefs.warn_before_following_links,
        );
        dirty
    }
}
