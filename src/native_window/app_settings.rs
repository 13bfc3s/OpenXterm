//! The settings window and its pages.

use super::*;

impl NativeWorkstationApp {
    /// What the page being drawn needs to know about itself.
    pub(super) fn settings_page_context(&self) -> SettingsPageContext {
        SettingsPageContext {
            page: self.settings_view.page,
            focus: self
                .settings_view
                .focus
                .filter(|(page, _)| *page == self.settings_view.page)
                .map(|(_, group)| group),
        }
    }

    /// The Settings pop-over: a search box, an icon tab row, then short grouped
    /// pages.
    ///
    /// Six pages replaced one endless scroll, which fixed "the clipboard
    /// controls are midway down a twelve-row Terminal list". Six pages still
    /// leave you guessing *which* page, so the search box is the way in that
    /// does not require knowing the layout: it searches every setting on every
    /// page - their labels, their descriptions, the words people actually use
    /// for them, and the keyboard gestures that do the same thing - and a
    /// result takes you to the group holding it.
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
                    if ui.button("Yes, keep it").clicked() {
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

    pub(super) fn show_settings(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::settings_catalog as catalog;
        use eframe::egui::RichText;

        self.show_scale_trial(ui.ctx());
        self.settings_search_ui(ui);
        ui.separator();

        ui.horizontal_wrapped(|ui| {
            for page in catalog::SettingsPage::ALL {
                let selected = self.settings_view.page == page;
                let response = ui.add(eframe::egui::SelectableLabel::new(
                    selected,
                    RichText::new(format!("{}  {}", settings_page_icon(page), page.label())),
                ));
                // The glyph is decorative; the name is the accessible label.
                response.widget_info(|| {
                    eframe::egui::WidgetInfo::selected(
                        eframe::egui::WidgetType::SelectableLabel,
                        ui.is_enabled(),
                        selected,
                        page.label(),
                    )
                });
                if response.clicked() && !selected {
                    self.settings_view.page = page;
                    // A page change is a new question, so the previous answer's
                    // highlight goes with it.
                    self.settings_view.focus = None;
                }
            }
        });
        ui.separator();
        ui.label(RichText::new(self.settings_view.page.summary()).weak());
        ui.add_space(10.0);

        let dirty = match self.settings_view.page {
            catalog::SettingsPage::General => self.settings_general(ui),
            catalog::SettingsPage::Appearance => self.settings_appearance(ui),
            catalog::SettingsPage::Terminal => self.settings_terminal(ui),
            catalog::SettingsPage::Clipboard => self.settings_clipboard(ui),
            catalog::SettingsPage::Logging => self.settings_logging(ui),
            catalog::SettingsPage::Snippets => self.settings_snippets(ui),
        };
        if dirty {
            let _ = self.prefs.save();
        }
    }

    /// The search box and its results.
    ///
    /// Results are drawn above the tab row and the page, so the page you are
    /// already on stays visible while you look - and the list is capped, so a
    /// vague query cannot push the settings themselves off screen.
    pub(super) fn settings_search_ui(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::settings_catalog as catalog;
        use eframe::egui::RichText;

        let field = ui
            .horizontal(|ui| {
                ui.label(egui_phosphor::regular::MAGNIFYING_GLASS);
                let field = ui.add(
                    eframe::egui::TextEdit::singleline(&mut self.settings_view.query)
                        .hint_text("Search all settings\u{2026}")
                        .desired_width(240.0),
                );
                if !self.settings_view.query.is_empty() && ui.small_button("Clear").clicked() {
                    self.settings_view.query.clear();
                }
                field
            })
            .inner;
        if std::mem::take(&mut self.settings_view.focus_search) {
            field.request_focus();
        }
        if field.changed() {
            self.settings_view.result = None;
        }
        // Up and Down walk the results from the field, and Enter opens the
        // one reached (or the first), so a setting is found without the mouse.
        let (down, up) = if field.has_focus() {
            ui.input_mut(|input| {
                (
                    input.consume_key(eframe::egui::Modifiers::NONE, eframe::egui::Key::ArrowDown),
                    input.consume_key(eframe::egui::Modifiers::NONE, eframe::egui::Key::ArrowUp),
                )
            })
        } else {
            (false, false)
        };
        let enter =
            field.lost_focus() && ui.input(|input| input.key_pressed(eframe::egui::Key::Enter));

        if self.settings_view.query.trim().is_empty() {
            return;
        }
        let hits = catalog::search(&self.settings_view.query);
        if hits.is_empty() {
            ui.label(
                RichText::new(format!(
                    "Nothing matches \u{201c}{}\u{201d}. Try a word from the setting, or the \
                     keys it changes.",
                    self.settings_view.query.trim()
                ))
                .weak(),
            );
            return;
        }

        let shown = hits.len().min(catalog::MAX_VISIBLE_RESULTS);
        let mut jump: Option<&catalog::SettingEntry> = None;
        for (pressed, is_down) in [(down, true), (up, false)] {
            if pressed {
                self.settings_view.result = crate::controllers::dialog_focus::result_step(
                    self.settings_view.result,
                    is_down,
                    shown,
                );
            }
        }
        if enter {
            jump = hits.get(self.settings_view.result.unwrap_or(0)).copied();
        }
        let reached = self.settings_view.result;
        eframe::egui::Frame::group(ui.style()).show(ui, |ui| {
            for (index, entry) in hits[..shown].iter().enumerate() {
                let response = ui
                    .vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(entry.label).strong());
                            ui.label(RichText::new(catalog::location(entry)).small().weak());
                            if let Some(shortcut) = entry.shortcut {
                                ui.label(RichText::new(shortcut).small().monospace().weak());
                            }
                        });
                        ui.label(RichText::new(entry.blurb).small().weak());
                    })
                    .response
                    .interact(eframe::egui::Sense::click());
                if response.hovered() {
                    ui.ctx()
                        .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
                }
                // The result the arrows reached: outlined, and named for a
                // screen reader as the one Enter opens.
                if reached == Some(index) {
                    ui.painter().rect_stroke(
                        response.rect.expand(2.0),
                        3.0,
                        ui.visuals().selection.stroke,
                    );
                }
                if response.clicked() {
                    jump = Some(entry);
                }
                ui.add_space(4.0);
            }
            if hits.len() > shown {
                ui.label(
                    RichText::new(format!(
                        "{} more \u{2014} add a word to narrow it.",
                        hits.len() - shown
                    ))
                    .small()
                    .weak(),
                );
            }
        });
        if let Some(entry) = jump {
            // The search has done its job, so it gets out of the way and the
            // group it found is outlined instead.
            self.settings_view.page = entry.page;
            self.settings_view.focus = Some((entry.page, entry.group));
            self.settings_view.query.clear();
            self.settings_view.result = None;
            ui.ctx()
                .data_mut(|data| data.insert_temp(SETTINGS_JUMP_PENDING.into(), true));
        }
        ui.add_space(6.0);
    }

    pub(super) fn settings_general(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        use eframe::egui::Grid;
        let ctx = self.settings_page_context();
        let mut dirty = false;
        settings_group(ui, ctx, "Interface scale", |ui| {
            Grid::new("settings-general-scale")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("UI scale");
                    ui.horizontal(|ui| {
                        let mut percent = self
                            .settings_view
                            .scale_drag
                            .unwrap_or((self.prefs.ui_scale * 100.0).round());
                        let slider = ui.add(
                            eframe::egui::Slider::new(
                                &mut percent,
                                (crate::ui_prefs::MIN_UI_SCALE * 100.0)
                                    ..=(crate::ui_prefs::MAX_UI_SCALE * 100.0),
                            )
                            .step_by(5.0)
                            .suffix("%"),
                        );
                        // While dragging only the number moves: rescaling
                        // under the pointer is what made the window jump.
                        // Letting go (or a typed value) tries the scale and
                        // asks whether to keep it.
                        if slider.dragged() && !slider.drag_stopped() {
                            self.settings_view.scale_drag = Some(percent);
                        }
                        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                            self.settings_view.scale_drag = None;
                            let chosen = crate::ui_prefs::clamp_ui_scale(percent / 100.0);
                            let now = ui.input(|input| input.time);
                            let previous = self.settings_view.scale_trial;
                            match crate::controllers::scale_trial::start(
                                self.prefs.ui_scale,
                                chosen,
                                previous,
                                now,
                            ) {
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
                        if self.prefs.ui_scale != 1.0 && ui.small_button("Reset").clicked() {
                            self.settings_view.scale_trial = None;
                            self.prefs.ui_scale = 1.0;
                            dirty = true;
                        }
                        ui.weak("whole-window zoom; also Ctrl+Shift+wheel");
                    });
                    ui.end_row();
                });
        });
        settings_group(ui, ctx, "Remote files pane", |ui| {
            Grid::new("settings-general-sftp-pane")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("On connect");
                    if ui
                        .checkbox(
                            &mut self.prefs.sftp_pane_on_connect,
                            "Show the remote files pane when a session opens",
                        )
                        .on_hover_text(
                            "Opens the sidebar on Remote files for sessions that can \
                             speak SFTP. The browser connects itself once the shell \
                             reports where it is.",
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.end_row();
                    ui.label("Follow terminal");
                    if ui
                        .checkbox(
                            &mut self.prefs.sftp_auto_follow,
                            "Follow the terminal automatically",
                        )
                        .on_hover_text(
                            "Moves the pane whenever the shell changes directory. Off, the \
                             pane's terminal-folder button goes there when you ask.",
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.end_row();
                    ui.label("Folders");
                    if ui
                        .checkbox(
                            &mut self.prefs.sidebar_single_click_open,
                            "Open folders with a single click",
                        )
                        .on_hover_text(
                            "In the sidebar's file panes. Off, one click selects a folder \
                             (so Delete and F2 act on it) and a double click opens it.",
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.end_row();
                    ui.label("Transfers at once");
                    if ui
                        .add(
                            eframe::egui::DragValue::new(&mut self.prefs.max_transfers_per_session)
                                .range(1..=crate::controllers::transfer_slots::MAX_PER_SESSION)
                                .suffix(" per session"),
                        )
                        .on_hover_text(
                            "Uploads and downloads beyond this wait as queued and start as \
                             others finish. Renames, deletes and new folders never wait.",
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.end_row();
                });
        });
        settings_group(ui, ctx, "Resize locks", |ui| {
            Grid::new("settings-general-locks")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Resize locks");
                    ui.vertical(|ui| {
                        // No blurb here: the group's own caption already says
                        // this, and saying it twice is what it looked like.
                        if ui
                            .checkbox(
                                &mut self.prefs.lock_panel_resizing,
                                "Lock panel dividers (sidebar edge and pane splitters)",
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                        if ui
                            .checkbox(
                                &mut self.prefs.lock_ui_scale,
                                "Lock UI scale (ignore Ctrl+Shift+wheel)",
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                        if ui
                            .checkbox(
                                &mut self.prefs.lock_terminal_font_zoom,
                                "Lock terminal font zoom (ignore Ctrl+wheel)",
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                    });
                    ui.end_row();
                });
        });
        settings_group(ui, ctx, "Window system", |ui| {
            dirty |= ui
                .checkbox(
                    &mut self.prefs.native_wayland,
                    "Use native Wayland on a Wayland desktop",
                )
                .on_hover_text(
                    "Sharper text at fractional scaling, but files dragged in from a file \
                     manager are not received: only XWayland gets them. Takes effect the \
                     next time OpenXterm starts. OPENXTERM_BACKEND=wayland or x11 overrides \
                     this for one run.",
                )
                .changed();
            ui.label(
                eframe::egui::RichText::new("Takes effect the next time OpenXterm starts.").weak(),
            );
        });
        settings_group(ui, ctx, "Quitting", |ui| {
            dirty |= ui
                .checkbox(
                    &mut self.prefs.confirm_quit,
                    "Ask before quitting while connected",
                )
                .on_hover_text(
                    "Quitting disconnects every remote session, closes tunnels and \
                     cancels transfers. With this on, OpenXterm says what will end and \
                     waits for Quit; with only local shells open it quits at once.",
                )
                .changed();
        });
        settings_group(ui, ctx, "Updates", |ui| {
            if ui
                .checkbox(
                    &mut self.prefs.check_updates_on_launch,
                    "Check for updates when OpenXterm starts",
                )
                .on_hover_text(concat!(
                    "Runs `git fetch` in the background at launch and shows a ",
                    "dismissible note in the status bar when the upstream ",
                    "branch is ahead. Off by default, since it touches the ",
                    "network every time you start."
                ))
                .changed()
            {
                dirty = true;
            }
            ui.label(
                eframe::egui::RichText::new(
                    "Help \u{203a} Check for updates\u{2026} runs the same check on demand.",
                )
                .weak(),
            );
        });
        settings_group(ui, ctx, "Configuration files", |ui| {
            // A path you cannot select is a path you have to retype, and these
            // are the two files anyone asking where their settings went needs.
            let mut path_row = |ui: &mut eframe::egui::Ui, label: &str, path: &std::path::Path| {
                // The path goes last and is cut to the width left, with the
                // whole of it on hover and behind Copy: shown in full, a long
                // path widened the Settings window past the screen's edges.
                ui.horizontal(|ui| {
                    ui.label(label);
                    if ui.small_button("Copy").clicked() {
                        let text = path.display().to_string();
                        ui.output_mut(|out| out.copied_text = text);
                        self.notices.info("path copied to the clipboard");
                    }
                    ui.add(
                        eframe::egui::Label::new(
                            eframe::egui::RichText::new(path.display().to_string())
                                .monospace()
                                .weak(),
                        )
                        .truncate(),
                    )
                    .on_hover_text(path.display().to_string());
                });
            };
            if let Some(path) = crate::ui_prefs::default_prefs_path() {
                path_row(ui, "Preferences (schemes, profiles)", &path);
            }
            if let Ok(path) = crate::session_store::default_sessions_path() {
                path_row(ui, "Saved sessions", &path);
            }
            ui.label(
                eframe::egui::RichText::new(concat!(
                    "Custom color schemes and terminal profiles can also be edited ",
                    "directly in prefs.json; changes to session data always use ",
                    "atomic writes."
                ))
                .small()
                .weak(),
            );
        });
        dirty
    }

    pub(super) fn settings_appearance(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        use crate::controllers::theme_palette;
        use eframe::egui::{Grid, RichText};

        let ctx = self.settings_page_context();
        let mut dirty = false;
        let system_dark = self.render.system_dark;

        settings_group(ui, ctx, "Application color scheme", |ui| {
            // The gallery's own key: the built-in's on-disk name, or the custom
            // scheme's name. A stale custom selection falls through to the
            // built-in it is already falling back to, so the card that is
            // outlined is the scheme actually on screen.
            let selected_custom = self
                .prefs
                .ui_theme_custom
                .as_deref()
                .filter(|name| self.prefs.custom_ui_themes.iter().any(|t| t.name == *name))
                .map(str::to_owned);
            let selected_key = selected_custom
                .map(|name| format!("{CUSTOM_SCHEME_KEY_PREFIX}{name}"))
                .unwrap_or_else(|| self.prefs.ui_theme.stored_name().to_string());
            let cards = ui_theme_cards(&self.prefs, system_dark);
            if let Some(key) = theme_gallery_ui(
                ui,
                &cards,
                Some(selected_key.as_str()),
                &mut self.settings_view.ui_theme_query,
                &mut self.settings_view.ui_theme_tone,
                "scheme",
                ThemeCardKind::Chrome,
            ) {
                match key.strip_prefix(CUSTOM_SCHEME_KEY_PREFIX) {
                    Some(name) => self.prefs.ui_theme_custom = Some(name.to_string()),
                    None => {
                        self.prefs.ui_theme = crate::ui_prefs::UiTheme::from_stored_name(&key);
                        self.prefs.ui_theme_custom = None;
                    }
                }
                dirty = true;
            }

            // What the scheme on screen actually reads like. A palette built or
            // imported by eye gives no way to know its text landed at 2.4:1,
            // and the two light collection schemes are genuinely thin.
            ui.separator();
            let palette = match resolve_ui_scheme(&self.prefs) {
                ResolvedUiScheme::Builtin(theme) => chrome_palette_for(theme, system_dark),
                ResolvedUiScheme::Custom(cfg) => theme_palette::ChromePalette::from_config(&cfg),
            };
            let readings = theme_palette::chrome_contrast(&palette);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Text contrast").small().strong());
                for reading in &readings {
                    ui.separator();
                    contrast_reading_ui(ui, reading);
                }
            });
            if let Some(worst) = theme_palette::weakest(&readings) {
                if !worst.grade.passes_body_text() {
                    ui.label(RichText::new(worst.grade.advice()).small().weak());
                }
            }
        });

        settings_group(ui, ctx, "Accent color", |ui| {
            let scheme_accent = match resolve_ui_scheme(&self.prefs) {
                ResolvedUiScheme::Builtin(theme) => chrome_palette_for(theme, system_dark).accent,
                ResolvedUiScheme::Custom(cfg) => cfg.accent,
            };
            ui.horizontal(|ui| {
                match self.prefs.ui_accent.as_mut() {
                    Some(accent) => {
                        if ui.color_edit_button_srgb(accent).changed() {
                            dirty = true;
                        }
                        ui.label("Custom accent");
                        if ui
                            .small_button("Use the scheme's own")
                            .on_hover_text("Back to whatever accent the selected scheme specifies.")
                            .clicked()
                        {
                            self.prefs.ui_accent = None;
                            dirty = true;
                        }
                    }
                    None => {
                        // Read-only: the scheme's accent is the scheme's, and
                        // editing it in place would silently create an override
                        // the user did not ask for.
                        let (rect, _) = ui.allocate_exact_size(
                            eframe::egui::vec2(20.0, 16.0),
                            eframe::egui::Sense::hover(),
                        );
                        let [r, g, b] = scheme_accent;
                        ui.painter().rect_filled(
                            rect,
                            3.0,
                            eframe::egui::Color32::from_rgb(r, g, b),
                        );
                        ui.label("The scheme's own accent");
                        if ui
                            .small_button("Override\u{2026}")
                            .on_hover_text(
                                "Keeps the scheme and replaces only its highlight color. \
                                 The pressed-button fill follows it.",
                            )
                            .clicked()
                        {
                            // Seeded from the scheme's accent, so the picker
                            // opens on the color being replaced rather than on
                            // black.
                            self.prefs.ui_accent = Some(scheme_accent);
                            dirty = true;
                        }
                    }
                }
            });
        });

        settings_group(ui, ctx, "Surfaces", |ui| {
            if ui
                .checkbox(
                    &mut self.prefs.gradients,
                    "Gradients and highlights on panels and buttons",
                )
                .on_hover_text(concat!(
                    "Subtle vertical shading with a lit top edge. Turn off for ",
                    "flat fills, which also draw slightly cheaper."
                ))
                .changed()
            {
                dirty = true;
            }
        });

        settings_group(ui, ctx, "Sidebar", |ui| {
            Grid::new("settings-sidebar")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Sidebar");
                    let mut sidebar_visible = !self.prefs.sidebar_collapsed;
                    if ui
                        .checkbox(
                            &mut sidebar_visible,
                            "Show the contextual sidebar (Ctrl+Shift+B)",
                        )
                        .changed()
                    {
                        self.prefs.sidebar_collapsed = !sidebar_visible;
                        dirty = true;
                    }
                    ui.end_row();
                });
        });

        settings_group(ui, ctx, "Custom chrome schemes", |ui| {
            self.show_ui_theme_editor(ui);
        });
        dirty
    }

    pub(super) fn settings_terminal(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        let ctx = self.settings_page_context();
        let mut dirty = false;
        settings_group(ui, ctx, "Text and colors", |ui| {
            dirty |= self.settings_terminal_text_colors(ui)
        });
        settings_group(ui, ctx, "Custom color schemes", |ui| {
            self.show_theme_editor(ui);
            self.show_scheme_transfer(ui);
        });
        settings_group(ui, ctx, "Terminal profiles", |ui| {
            self.settings_terminal_profiles(ui)
        });
        settings_group(ui, ctx, "Behavior", |ui| {
            dirty |= self.settings_terminal_behavior(ui)
        });
        dirty
    }

    pub(super) fn settings_clipboard(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        use eframe::egui::Grid;
        let ctx = self.settings_page_context();
        let mut dirty = false;
        settings_group(ui, ctx, "Copy and paste", |ui| {
            Grid::new("settings-clipboard")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Selection");
                    if ui
                        .checkbox(
                            &mut self.prefs.copy_on_select,
                            "Copy selection to clipboard (select to copy)",
                        )
                        .on_hover_text("With this off, copying needs the copy chord below.")
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.end_row();
                    ui.label("Paste safety");
                    if ui
                        .checkbox(
                            &mut self.prefs.confirm_risky_paste,
                            "Show a paste first when it would run several lines or \
                             has invisible characters",
                        )
                        .on_hover_text(
                            "Text copied from a web page can carry hidden commands and \
                             newlines. Several lines pasted into a shell without \
                             bracketed paste run one after another as they arrive.",
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.end_row();
                    // Whichever chord is bound to the clipboard, the other
                    // half of the pair reaches the shell as its control
                    // byte - so Ctrl+C can always either copy or interrupt,
                    // never neither.
                    ui.label("Copy chord");
                    let combo = eframe::egui::ComboBox::from_id_source("settings-copy-chord")
                        .selected_text(self.prefs.copy_chord.copy_label())
                        .show_ui(ui, |ui| {
                            for chord in crate::ui_prefs::ClipboardChord::ALL {
                                if ui
                                    .selectable_value(
                                        &mut self.prefs.copy_chord,
                                        chord,
                                        chord.copy_label(),
                                    )
                                    .changed()
                                {
                                    dirty = true;
                                }
                            }
                        });
                    if let Some(i) = combo_arrow_keys(
                        &combo.response,
                        crate::ui_prefs::ClipboardChord::ALL
                            .iter()
                            .position(|m| *m == self.prefs.copy_chord),
                        crate::ui_prefs::ClipboardChord::ALL.len(),
                    ) {
                        self.prefs.copy_chord = crate::ui_prefs::ClipboardChord::ALL[i];
                        dirty = true;
                    }
                    ui.end_row();
                    ui.label("Paste chord");
                    let combo = eframe::egui::ComboBox::from_id_source("settings-paste-chord")
                        .selected_text(self.prefs.paste_chord.paste_label())
                        .show_ui(ui, |ui| {
                            for chord in crate::ui_prefs::ClipboardChord::ALL {
                                if ui
                                    .selectable_value(
                                        &mut self.prefs.paste_chord,
                                        chord,
                                        chord.paste_label(),
                                    )
                                    .changed()
                                {
                                    dirty = true;
                                }
                            }
                        });
                    if let Some(i) = combo_arrow_keys(
                        &combo.response,
                        crate::ui_prefs::ClipboardChord::ALL
                            .iter()
                            .position(|m| *m == self.prefs.paste_chord),
                        crate::ui_prefs::ClipboardChord::ALL.len(),
                    ) {
                        self.prefs.paste_chord = crate::ui_prefs::ClipboardChord::ALL[i];
                        dirty = true;
                    }
                    ui.end_row();
                    ui.label("Mouse paste");
                    let combo = eframe::egui::ComboBox::from_id_source("settings-mouse-paste")
                        .selected_text(self.prefs.mouse_paste.label())
                        .show_ui(ui, |ui| {
                            for option in crate::ui_prefs::MousePaste::ALL {
                                if ui
                                    .selectable_value(
                                        &mut self.prefs.mouse_paste,
                                        option,
                                        option.label(),
                                    )
                                    .changed()
                                {
                                    dirty = true;
                                }
                            }
                        });
                    if let Some(i) = combo_arrow_keys(
                        &combo.response,
                        crate::ui_prefs::MousePaste::ALL
                            .iter()
                            .position(|m| *m == self.prefs.mouse_paste),
                        crate::ui_prefs::MousePaste::ALL.len(),
                    ) {
                        self.prefs.mouse_paste = crate::ui_prefs::MousePaste::ALL[i];
                        dirty = true;
                    }
                    ui.end_row();
                });
        });
        settings_group(ui, ctx, "Terminal applications", |ui| {
            Grid::new("settings-clipboard-osc52")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Remote clipboard");
                    let combo = eframe::egui::ComboBox::from_id_source("settings-osc52-policy")
                        .selected_text(self.prefs.osc52_policy.label())
                        .show_ui(ui, |ui| {
                            for policy in crate::ui_prefs::Osc52Policy::ALL {
                                if ui
                                    .selectable_value(
                                        &mut self.prefs.osc52_policy,
                                        policy,
                                        policy.label(),
                                    )
                                    .changed()
                                {
                                    dirty = true;
                                }
                            }
                        });
                    if let Some(i) = combo_arrow_keys(
                        &combo.response,
                        crate::ui_prefs::Osc52Policy::ALL
                            .iter()
                            .position(|m| *m == self.prefs.osc52_policy),
                        crate::ui_prefs::Osc52Policy::ALL.len(),
                    ) {
                        self.prefs.osc52_policy = crate::ui_prefs::Osc52Policy::ALL[i];
                        dirty = true;
                    }
                    ui.end_row();
                });
        });
        dirty
    }

    pub(super) fn settings_logging(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        use eframe::egui::Grid;
        let ctx = self.settings_page_context();
        let mut dirty = false;
        let mut open_log_folder = None;
        settings_group(ui, ctx, "Session history on disk", |ui| {
            Grid::new("settings-logging")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Save history");
                    if ui
                        .checkbox(
                            &mut self.prefs.save_history_to_disk,
                            "Store each remote host's output on disk",
                        )
                        .on_hover_text(
                            "One log file per host/IP under the config directory; \
                                 reconnecting appends to the same file. Captured output \
                                 can include secrets echoed to the terminal.",
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.end_row();
                    if self.prefs.save_history_to_disk {
                        // The destination used to be invisible as well as
                        // unconfigurable: enabling history gave no clue where the
                        // logs went, and no way to put them anywhere else.
                        ui.label("Storage folder");
                        ui.vertical(|ui| {
                            let field = ui.add(
                                eframe::egui::TextEdit::singleline(&mut self.prefs.output_dir)
                                    .hint_text("default location")
                                    .desired_width(280.0),
                            );
                            if field.changed() {
                                dirty = true;
                            }
                            match crate::ui_prefs::output_dir_problem(&self.prefs.output_dir) {
                                Some(problem) => {
                                    ui.colored_label(
                                        eframe::egui::Color32::from_rgb(230, 160, 60),
                                        problem,
                                    );
                                }
                                // Always name the resolved directory, default or
                                // not - knowing where the output landed is the
                                // point of the setting.
                                None => {
                                    let resolved = self
                                        .prefs
                                        .history_dir()
                                        .map(|dir| dir.display().to_string())
                                        .unwrap_or_else(|| {
                                            "unavailable: no config directory".to_string()
                                        });
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            eframe::egui::RichText::new(format!(
                                                "Logs: {resolved}"
                                            ))
                                            .monospace()
                                            .weak(),
                                        );
                                        let folder =
                                            self.prefs.history_dir().filter(|dir| dir.is_dir());
                                        if ui
                                            .add_enabled(
                                                folder.is_some(),
                                                eframe::egui::Button::new("Open folder").small(),
                                            )
                                            .on_disabled_hover_text(
                                                "Created when the first session is logged",
                                            )
                                            .clicked()
                                        {
                                            open_log_folder = folder;
                                        }
                                    });
                                }
                            }
                        })
                        .response
                        .on_hover_text(
                            "Absolute path, or one starting with '~/'. Leave empty for the \
                             default. Also where 'Save terminal text' writes a transcript \
                             (which otherwise goes to your home directory).",
                        );
                        ui.end_row();
                        ui.label("Retention");
                        ui.horizontal(|ui| {
                            let combo =
                                eframe::egui::ComboBox::from_id_source("settings-history-mode")
                                    .selected_text(self.prefs.history_mode.label())
                                    .show_ui(ui, |ui| {
                                        for mode in crate::ui_prefs::HistoryMode::ALL {
                                            if ui
                                                .selectable_label(
                                                    self.prefs.history_mode == mode,
                                                    mode.label(),
                                                )
                                                .clicked()
                                            {
                                                self.prefs.history_mode = mode;
                                                dirty = true;
                                            }
                                        }
                                    });
                            if let Some(i) = combo_arrow_keys(
                                &combo.response,
                                crate::ui_prefs::HistoryMode::ALL
                                    .iter()
                                    .position(|m| *m == self.prefs.history_mode),
                                crate::ui_prefs::HistoryMode::ALL.len(),
                            ) {
                                self.prefs.history_mode = crate::ui_prefs::HistoryMode::ALL[i];
                                dirty = true;
                            }
                            match self.prefs.history_mode {
                                crate::ui_prefs::HistoryMode::Lines => {
                                    let response = ui.add(
                                        eframe::egui::DragValue::new(&mut self.prefs.history_lines)
                                            .speed(100.0)
                                            .range(
                                                crate::terminal_history::MIN_HISTORY_LINES
                                                    ..=crate::terminal_history::MAX_HISTORY_LINES,
                                            ),
                                    );
                                    let mut changed = response.changed();
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        if ui.small_button("\u{25b2}").clicked() {
                                            self.prefs.history_lines =
                                                crate::terminal_history::clamp_history_lines(
                                                    self.prefs.history_lines.saturating_add(1000),
                                                );
                                            changed = true;
                                        }
                                        if ui.small_button("\u{25bc}").clicked() {
                                            self.prefs.history_lines =
                                                crate::terminal_history::clamp_history_lines(
                                                    self.prefs.history_lines.saturating_sub(1000),
                                                );
                                            changed = true;
                                        }
                                    });
                                    ui.weak("lines");
                                    if changed {
                                        dirty = true;
                                    }
                                }
                                crate::ui_prefs::HistoryMode::Size => {
                                    let response = ui.add(
                                        eframe::egui::DragValue::new(
                                            &mut self.prefs.history_size_value,
                                        )
                                        .speed(1.0)
                                        .range(1.0..=100_000.0),
                                    );
                                    let mut changed = response.changed();
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        if ui.small_button("\u{25b2}").clicked() {
                                            self.prefs.history_size_value =
                                                (self.prefs.history_size_value + 1.0)
                                                    .min(100_000.0);
                                            changed = true;
                                        }
                                        if ui.small_button("\u{25bc}").clicked() {
                                            self.prefs.history_size_value =
                                                (self.prefs.history_size_value - 1.0).max(1.0);
                                            changed = true;
                                        }
                                    });
                                    let combo = eframe::egui::ComboBox::from_id_source(
                                        "settings-history-unit",
                                    )
                                    .selected_text(self.prefs.history_size_unit.label())
                                    .show_ui(ui, |ui| {
                                        for unit in crate::ui_prefs::HistorySizeUnit::ALL {
                                            if ui
                                                .selectable_label(
                                                    self.prefs.history_size_unit == unit,
                                                    unit.label(),
                                                )
                                                .clicked()
                                            {
                                                self.prefs.history_size_unit = unit;
                                                changed = true;
                                            }
                                        }
                                    });
                                    if let Some(i) = combo_arrow_keys(
                                        &combo.response,
                                        crate::ui_prefs::HistorySizeUnit::ALL
                                            .iter()
                                            .position(|m| *m == self.prefs.history_size_unit),
                                        crate::ui_prefs::HistorySizeUnit::ALL.len(),
                                    ) {
                                        self.prefs.history_size_unit =
                                            crate::ui_prefs::HistorySizeUnit::ALL[i];
                                        changed = true;
                                    }
                                    if changed {
                                        dirty = true;
                                    }
                                }
                                crate::ui_prefs::HistoryMode::Unlimited => {
                                    ui.weak("keeps everything (file grows without bound)");
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
        });
        if let Some(folder) = open_log_folder {
            self.open_with_desktop(&folder);
        }
        dirty
    }

    pub(super) fn settings_snippets(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        let ctx = self.settings_page_context();
        settings_group(ui, ctx, "Snippets", |ui| self.snippets_editor(ui))
    }

    /// The snippets table and its add form.
    pub(super) fn snippets_editor(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        ui.label(concat!(
            "Auto-run snippets execute immediately; others are left on the ",
            "prompt for editing. While Broadcast is on, a snippet goes to ",
            "every open pane."
        ));
        ui.add_space(6.0);
        let mut remove: Option<usize> = None;
        eframe::egui::Grid::new("snippets")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                for (index, snippet) in self.prefs.snippets.iter().enumerate() {
                    ui.label(&snippet.name);
                    let mut preview: String = snippet.command.chars().take(60).collect();
                    if preview.len() < snippet.command.len() {
                        preview.push('\u{2026}');
                    }
                    ui.label(preview.replace(['\r', '\n'], " "));
                    ui.label(if snippet.auto_run {
                        "auto-run"
                    } else {
                        "edit first"
                    });
                    if ui.small_button("Remove").clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
            });
        if let Some(index) = remove {
            self.prefs.snippets.remove(index);
            let _ = self.prefs.save();
        }
        // Wraps rather than running off a narrow window's edge.
        ui.horizontal_wrapped(|ui| {
            ui.label("Name");
            ui.add(
                eframe::egui::TextEdit::singleline(&mut self.settings_view.snippet_form.name)
                    .desired_width(120.0),
            );
            ui.label("Command");
            ui.add(
                eframe::egui::TextEdit::singleline(&mut self.settings_view.snippet_form.command)
                    .desired_width(240.0),
            );
            ui.checkbox(&mut self.settings_view.snippet_form.auto_run, "Auto-run");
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
                    let mut snippet = self.settings_view.snippet_form.clone();
                    snippet.name = name;
                    self.prefs.snippets.push(snippet);
                    self.settings_view.snippet_form = crate::ui_prefs::SnippetConfig::default();
                    let _ = self.prefs.save();
                    self.notices.acknowledge_all();
                }
            }
        });
        false
    }

    /// The terminal scheme gallery, its contrast report and text options. Returns whether a preference changed.
    pub(super) fn settings_terminal_text_colors(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        use eframe::egui::Grid;
        let mut dirty = false;
        let cards = terminal_scheme_cards(&self.prefs);
        if let Some(key) = theme_gallery_ui(
            ui,
            &cards,
            Some(self.prefs.terminal_theme.as_str()),
            &mut self.settings_view.term_theme_query,
            &mut self.settings_view.term_theme_tone,
            "scheme",
            ThemeCardKind::Terminal,
        ) {
            self.prefs.terminal_theme = key;
            dirty = true;
        }

        // What the selected scheme reads like, and which of its slots will
        // disappear into its own background. A vanished prompt is how users
        // describe that second one, and nothing before this said it.
        ui.separator();
        let custom: Vec<crate::term_render::TermTheme> = self
            .prefs
            .custom_themes
            .iter()
            .map(crate::ui_prefs::CustomThemeConfig::to_theme)
            .collect();
        let theme = crate::term_render::theme_by_name(&self.prefs.terminal_theme, &custom);
        let rgb = |color: eframe::egui::Color32| [color.r(), color.g(), color.b()];
        let report = crate::controllers::theme_palette::terminal_contrast(
            rgb(theme.background),
            rgb(theme.foreground),
            &theme.ansi.map(rgb),
        );
        let color = if report.text_grade.passes_body_text() {
            ui.visuals().weak_text_color()
        } else {
            eframe::egui::Color32::from_rgb(230, 160, 60)
        };
        ui.colored_label(color, report.summary())
            .on_hover_text(format!(
                "{} A slot listed as low contrast is under 3:1 against this scheme's \
                 background - slot 0 usually is, by design.",
                report.text_grade.advice()
            ));
        ui.add_space(6.0);

        Grid::new("settings-terminal-text")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Font");
                ui.horizontal(|ui| {
                    let selected_label = self
                        .prefs
                        .terminal_font_family
                        .clone()
                        .unwrap_or_else(|| "Default (bundled)".to_string());
                    let combo = eframe::egui::ComboBox::from_id_source("settings-terminal-font")
                        .selected_text(selected_label)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    self.prefs.terminal_font_family.is_none(),
                                    "Default (bundled)",
                                )
                                .clicked()
                            {
                                self.prefs.terminal_font_family = None;
                                dirty = true;
                            }
                            for font in &self.render.available_fonts {
                                let selected = self.prefs.terminal_font_family.as_deref()
                                    == Some(font.name.as_str());
                                if ui.selectable_label(selected, &font.name).clicked() {
                                    self.prefs.terminal_font_family = Some(font.name.clone());
                                    dirty = true;
                                }
                            }
                        });
                    if let Some(i) = combo_arrow_keys(
                        &combo.response,
                        match &self.prefs.terminal_font_family {
                            None => Some(0),
                            Some(name) => self
                                .render
                                .available_fonts
                                .iter()
                                .position(|font| &font.name == name)
                                .map(|at| at + 1),
                        },
                        self.render.available_fonts.len() + 1,
                    ) {
                        self.prefs.terminal_font_family = i
                            .checked_sub(1)
                            .map(|at| self.render.available_fonts[at].name.clone());
                        dirty = true;
                    }
                    if self.render.available_fonts.is_empty() {
                        ui.weak("no extra monospace fonts found");
                    }
                });
                ui.end_row();
                ui.label("Font size");
                ui.horizontal(|ui| {
                    if ui.small_button("-").clicked() && self.prefs.font_size > 8.0 {
                        self.prefs.font_size -= 1.0;
                        dirty = true;
                    }
                    ui.label(format!("{:.0}pt", self.prefs.font_size));
                    if ui.small_button("+").clicked() && self.prefs.font_size < 32.0 {
                        self.prefs.font_size += 1.0;
                        dirty = true;
                    }
                    if self.prefs.font_size != crate::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE
                        && ui
                            .small_button("Reset")
                            .on_hover_text(format!(
                                "Back to {:.0}pt (Ctrl+0)",
                                crate::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE
                            ))
                            .clicked()
                    {
                        self.prefs.font_size = crate::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE;
                        dirty = true;
                    }
                    ui.weak("Ctrl+wheel over a terminal, Ctrl+= / Ctrl+-");
                });
                ui.end_row();
            });
        dirty
    }

    /// Terminal profiles: the list, and the form for one.
    pub(super) fn settings_terminal_profiles(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::Grid;
        ui.label(concat!(
            "Named presets for shell, color scheme, and font size. Assign a ",
            "profile to a saved session (its 'terminal profile' field) or ",
            "pick one above for local shells; unset fields use the global ",
            "Options-menu settings."
        ));
        let mut remove: Option<usize> = None;
        eframe::egui::Grid::new("terminal_profiles")
            .num_columns(7)
            .striped(true)
            .show(ui, |ui| {
                for (index, profile) in self.prefs.terminal_profiles.iter().enumerate() {
                    ui.label(&profile.name);
                    ui.label(profile.shell.as_deref().unwrap_or("$SHELL"));
                    ui.label(profile.theme.as_deref().unwrap_or("(global theme)"));
                    ui.label(
                        profile
                            .font_size
                            .map(|size| format!("{size:.0}pt"))
                            .unwrap_or_else(|| "(global size)".to_string()),
                    );
                    ui.label(profile.font_family.as_deref().unwrap_or("(global font)"));
                    ui.label(
                        profile
                            .working_directory
                            .as_deref()
                            .unwrap_or("(inherited folder)"),
                    );
                    if ui.small_button("Remove").clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
            });
        if let Some(index) = remove {
            let removed = self.prefs.terminal_profiles.remove(index);
            if self.settings_view.selected_profile.as_deref() == Some(&removed.name) {
                self.settings_view.selected_profile = None;
            }
            let _ = self.prefs.save();
        }
        Grid::new("terminal_profile_form")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Name");
                ui.add(
                    eframe::egui::TextEdit::singleline(&mut self.settings_view.profile_form.name)
                        .desired_width(100.0),
                );
                ui.end_row();

                ui.label("Shell");
                let mut shell = self
                    .settings_view
                    .profile_form
                    .shell
                    .clone()
                    .unwrap_or_default();
                if ui
                    .add(eframe::egui::TextEdit::singleline(&mut shell).desired_width(120.0))
                    .changed()
                {
                    self.settings_view.profile_form.shell =
                        (!shell.trim().is_empty()).then_some(shell);
                }
                ui.end_row();

                ui.label("Theme");
                let theme_label = self
                    .settings_view
                    .profile_form
                    .theme
                    .clone()
                    .unwrap_or_else(|| "(global)".to_string());
                let mut names: Vec<String> = crate::term_render::builtin_themes()
                    .iter()
                    .map(|theme| theme.name.to_string())
                    .collect();
                names.extend(self.prefs.custom_themes.iter().map(|t| t.name.clone()));
                let combo = eframe::egui::ComboBox::from_id_source("profile-theme")
                    .selected_text(theme_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                self.settings_view.profile_form.theme.is_none(),
                                "(global)",
                            )
                            .clicked()
                        {
                            self.settings_view.profile_form.theme = None;
                        }
                        for name in &names {
                            let selected =
                                self.settings_view.profile_form.theme.as_ref() == Some(name);
                            if ui.selectable_label(selected, name).clicked() {
                                self.settings_view.profile_form.theme = Some(name.clone());
                            }
                        }
                    });
                let at = match &self.settings_view.profile_form.theme {
                    None => Some(0),
                    Some(theme) => names.iter().position(|name| name == theme).map(|at| at + 1),
                };
                if let Some(i) = combo_arrow_keys(&combo.response, at, names.len() + 1) {
                    self.settings_view.profile_form.theme =
                        i.checked_sub(1).map(|at| names[at].clone());
                }
                ui.end_row();

                ui.label("Font");
                let mut font = self
                    .settings_view
                    .profile_form
                    .font_size
                    .map(|size| format!("{size:.0}"))
                    .unwrap_or_default();
                if ui
                    .add(eframe::egui::TextEdit::singleline(&mut font).desired_width(40.0))
                    .changed()
                {
                    self.settings_view.profile_form.font_size = font.trim().parse::<f32>().ok();
                }
                ui.end_row();

                ui.label("Font family");
                let family_label = self
                    .settings_view
                    .profile_form
                    .font_family
                    .clone()
                    .unwrap_or_else(|| "(global)".to_string());
                let families: Vec<String> = self
                    .render
                    .available_fonts
                    .iter()
                    .map(|font| font.name.clone())
                    .collect();
                let combo = eframe::egui::ComboBox::from_id_source("profile-font-family")
                    .selected_text(family_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                self.settings_view.profile_form.font_family.is_none(),
                                "(global)",
                            )
                            .clicked()
                        {
                            self.settings_view.profile_form.font_family = None;
                        }
                        for name in &families {
                            let selected =
                                self.settings_view.profile_form.font_family.as_ref() == Some(name);
                            if ui.selectable_label(selected, name).clicked() {
                                self.settings_view.profile_form.font_family = Some(name.clone());
                            }
                        }
                    });
                let at = match &self.settings_view.profile_form.font_family {
                    None => Some(0),
                    Some(family) => families
                        .iter()
                        .position(|name| name == family)
                        .map(|at| at + 1),
                };
                if let Some(i) = combo_arrow_keys(&combo.response, at, families.len() + 1) {
                    self.settings_view.profile_form.font_family =
                        i.checked_sub(1).map(|at| families[at].clone());
                }
                ui.end_row();

                ui.label("Working folder");
                let mut folder = self
                    .settings_view
                    .profile_form
                    .working_directory
                    .clone()
                    .unwrap_or_default();
                if ui
                    .add(
                        eframe::egui::TextEdit::singleline(&mut folder)
                            .hint_text("~/src/project")
                            .desired_width(160.0),
                    )
                    .changed()
                {
                    self.settings_view.profile_form.working_directory =
                        (!folder.trim().is_empty()).then_some(folder);
                }
                ui.end_row();
            });
        if ui.button("Add profile").clicked() {
            let name = self.settings_view.profile_form.name.trim().to_string();
            if name.is_empty() {
                self.notices.error("profile name is required".to_string());
            } else if self.prefs.profile(&name).is_some() {
                self.notices
                    .error(format!("a profile named '{name}' already exists"));
            } else {
                let mut profile = self.settings_view.profile_form.clone();
                profile.name = name;
                self.prefs.terminal_profiles.push(profile);
                self.settings_view.profile_form = crate::ui_prefs::TerminalProfileConfig::default();
                let _ = self.prefs.save();
                self.notices.acknowledge_all();
            }
        }
    }

    /// Scrollback, bell, cursor and the other terminal behaviours. Returns whether a preference changed.
    pub(super) fn settings_terminal_behavior(&mut self, ui: &mut eframe::egui::Ui) -> bool {
        use eframe::egui::Grid;
        let mut dirty = false;
        Grid::new("settings-terminal-behavior")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Persistent local shells");
                dirty |= ui.checkbox(&mut self.prefs.persistent_local_shells, "Keep new local shells running after exit")
                    .on_hover_text("Local-only workspaces reopen automatically. For mixed workspaces choose Recover previous sessions. Recent output and folders are saved unencrypted every 5 seconds, even while detached. Close individual tabs to stop them.").changed();
                ui.end_row();
                ui.label("Scrollback");
                ui.horizontal(|ui| {
                    let response = ui.add(
                        eframe::egui::DragValue::new(&mut self.prefs.scrollback_limit)
                            .speed(25.0)
                            .range(
                                crate::term_screen::MIN_SCROLLBACK
                                    ..=crate::term_screen::MAX_SCROLLBACK,
                            ),
                    );
                    ui.weak("lines kept above the screen");
                    if response.changed() {
                        // Apply the new cap to every open pane at once
                        // so the change takes effect without a respawn.
                        let limit = self.prefs.scrollback_limit;
                        for (_, pane) in self.terminals.iter_mut() {
                            pane.set_scrollback_limit(limit);
                        }
                        dirty = true;
                    }
                });
                ui.end_row();
                ui.label("Bell");
                let combo = eframe::egui::ComboBox::from_id_source("settings-terminal-bell")
                    .selected_text(self.prefs.terminal_bell.label())
                    .show_ui(ui, |ui| {
                        for mode in crate::ui_prefs::TerminalBell::ALL {
                            if ui
                                .selectable_label(self.prefs.terminal_bell == mode, mode.label())
                                .clicked()
                            {
                                self.prefs.terminal_bell = mode;
                                dirty = true;
                            }
                        }
                    });
                if let Some(i) = combo_arrow_keys(
                    &combo.response,
                    crate::ui_prefs::TerminalBell::ALL
                        .iter()
                        .position(|m| *m == self.prefs.terminal_bell),
                    crate::ui_prefs::TerminalBell::ALL.len(),
                ) {
                    self.prefs.terminal_bell = crate::ui_prefs::TerminalBell::ALL[i];
                    dirty = true;
                }
                ui.end_row();
                ui.label("Reduce motion");
                ui.horizontal(|ui| {
                    let combo = eframe::egui::ComboBox::from_id_source("settings-reduce-motion")
                        .selected_text(self.prefs.reduce_motion.label())
                        .show_ui(ui, |ui| {
                            for mode in crate::ui_prefs::ReduceMotion::ALL {
                                if ui
                                    .selectable_label(
                                        self.prefs.reduce_motion == mode,
                                        mode.label(),
                                    )
                                    .clicked()
                                {
                                    self.prefs.reduce_motion = mode;
                                    dirty = true;
                                }
                            }
                        })
                        .response
                        .on_hover_text(
                            "The bell becomes a still border, blinking text stays lit, \
                             and animations jump to their end",
                        );
                    if let Some(i) = combo_arrow_keys(
                        &combo,
                        crate::ui_prefs::ReduceMotion::ALL
                            .iter()
                            .position(|m| *m == self.prefs.reduce_motion),
                        crate::ui_prefs::ReduceMotion::ALL.len(),
                    ) {
                        self.prefs.reduce_motion = crate::ui_prefs::ReduceMotion::ALL[i];
                        dirty = true;
                    }
                    if self.prefs.reduce_motion == crate::ui_prefs::ReduceMotion::System {
                        ui.weak(match self.render.desktop_reduces_motion {
                            Some(true) => "(desktop: on)",
                            Some(false) => "(desktop: off)",
                            None => "(desktop setting not readable: off)",
                        });
                    }
                });
                ui.end_row();
                ui.label("Output highlighting");
                if ui
                    .checkbox(
                        &mut self.prefs.highlight_output,
                        "Highlight URLs, IPs, and errors",
                    )
                    .changed()
                {
                    dirty = true;
                }
                ui.end_row();
                ui.label("Links");
                if ui
                    .checkbox(
                        &mut self.prefs.warn_before_following_links,
                        "Warn before following links (Ctrl+click opens a link)",
                    )
                    .changed()
                {
                    dirty = true;
                }
                ui.end_row();
            });
        dirty
    }
}
