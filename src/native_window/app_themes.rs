//! Theme and scheme editors.

use super::*;

impl NativeWorkstationApp {
    /// The custom color scheme editor in Settings: list, edit, and build
    /// themes with color pickers instead of hand-editing prefs.json.
    pub(super) fn show_ui_theme_editor(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::theme_palette;

        ui.weak(concat!(
            "Saved schemes join the presets in the gallery above. Edit copies a ",
            "scheme into the form; saving under the same name updates it, and ",
            "saving selects it."
        ));

        // Ten colors is a lot to pick by hand, and the derivation that builds
        // the nineteen imported schemes' chrome works on any scheme at all - so
        // it is offered as a starting point rather than reserved for the
        // bundled ones. This is what "make the window match my terminal" was.
        ui.horizontal_wrapped(|ui| {
            let scheme_name = self.prefs.terminal_theme.clone();
            if ui
                .button(format!("Start from '{scheme_name}'"))
                .on_hover_text(concat!(
                    "Derives all ten chrome colors from the selected terminal ",
                    "color scheme - its background and foreground become the ",
                    "surface ramp and the text, and its most colorful bright ",
                    "ANSI slot becomes the accent. Loaded into the form below, ",
                    "not saved, so you can adjust it first."
                ))
                .clicked()
            {
                let custom: Vec<crate::term_render::TermTheme> = self
                    .prefs
                    .custom_themes
                    .iter()
                    .map(crate::ui_prefs::CustomThemeConfig::to_theme)
                    .collect();
                let theme = crate::term_render::theme_by_name(&scheme_name, &custom);
                let rgb = |color: eframe::egui::Color32| [color.r(), color.g(), color.b()];
                let palette = theme_palette::derive_chrome(
                    rgb(theme.background),
                    rgb(theme.foreground),
                    &theme.ansi.map(rgb),
                );
                // Named after its source, and made unique against the schemes
                // that already exist so a second derivation does not silently
                // replace the first.
                let mut taken: Vec<String> = crate::ui_prefs::UiTheme::ALL
                    .iter()
                    .map(|theme| theme.label().to_string())
                    .collect();
                taken.extend(self.prefs.custom_ui_themes.iter().map(|t| t.name.clone()));
                self.settings_view.ui_theme_form =
                    palette.to_config(crate::controllers::scheme_io::unique_name(
                        &format!("{scheme_name} chrome"),
                        &taken,
                    ));
            }
            if ui
                .button("Start from the current window")
                .on_hover_text("Loads the scheme now on screen into the form, as a base to change.")
                .clicked()
            {
                let palette = match resolve_ui_scheme(&self.prefs) {
                    ResolvedUiScheme::Builtin(theme) => {
                        chrome_palette_for(theme, self.render.system_dark)
                    }
                    ResolvedUiScheme::Custom(cfg) => {
                        theme_palette::ChromePalette::from_config(&cfg)
                    }
                };
                let mut taken: Vec<String> = crate::ui_prefs::UiTheme::ALL
                    .iter()
                    .map(|theme| theme.label().to_string())
                    .collect();
                taken.extend(self.prefs.custom_ui_themes.iter().map(|t| t.name.clone()));
                self.settings_view.ui_theme_form = palette.to_config(
                    crate::controllers::scheme_io::unique_name("My scheme", &taken),
                );
            }
        });
        ui.add_space(6.0);

        let mut remove: Option<usize> = None;
        let mut edit: Option<usize> = None;
        eframe::egui::Grid::new("custom_ui_themes")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                for (index, theme) in self.prefs.custom_ui_themes.iter().enumerate() {
                    ui.label(&theme.name);
                    ui.horizontal(|ui| {
                        // Swatch strip previews the key palette slots.
                        for [r, g, b] in [
                            theme.background,
                            theme.panel,
                            theme.widget,
                            theme.accent,
                            theme.text,
                        ] {
                            let (rect, _) = ui.allocate_exact_size(
                                eframe::egui::vec2(12.0, 12.0),
                                eframe::egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                rect,
                                2.0,
                                eframe::egui::Color32::from_rgb(r, g, b),
                            );
                        }
                    });
                    if ui.small_button("Edit").clicked() {
                        edit = Some(index);
                    }
                    if ui.small_button("Remove").clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
            });
        if let Some(index) = edit {
            self.settings_view.ui_theme_form = self.prefs.custom_ui_themes[index].clone();
        }
        if let Some(index) = remove {
            let removed = self.prefs.custom_ui_themes.remove(index);
            // Deselect a removed scheme so the UI reverts to its preset.
            if self.prefs.ui_theme_custom.as_deref() == Some(removed.name.as_str()) {
                self.prefs.ui_theme_custom = None;
            }
            let _ = self.prefs.save();
        }

        eframe::egui::Grid::new("custom_ui_theme_form")
            .num_columns(4)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Name");
                ui.add(
                    eframe::egui::TextEdit::singleline(&mut self.settings_view.ui_theme_form.name)
                        .desired_width(140.0),
                );
                ui.checkbox(&mut self.settings_view.ui_theme_form.dark, "Dark base");
                ui.end_row();

                // Each labeled color picker edits one palette slot.
                let swatch = |ui: &mut eframe::egui::Ui, label: &str, color: &mut [u8; 3]| {
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(color);
                        ui.label(label);
                    });
                };
                swatch(
                    ui,
                    "Background",
                    &mut self.settings_view.ui_theme_form.background,
                );
                swatch(ui, "Panels", &mut self.settings_view.ui_theme_form.panel);
                swatch(ui, "Inset", &mut self.settings_view.ui_theme_form.inset);
                swatch(ui, "Striped", &mut self.settings_view.ui_theme_form.striped);
                ui.end_row();
                swatch(ui, "Widget", &mut self.settings_view.ui_theme_form.widget);
                swatch(
                    ui,
                    "Widget hover",
                    &mut self.settings_view.ui_theme_form.widget_hover,
                );
                swatch(
                    ui,
                    "Widget active",
                    &mut self.settings_view.ui_theme_form.widget_active,
                );
                swatch(ui, "Outline", &mut self.settings_view.ui_theme_form.outline);
                ui.end_row();
                swatch(ui, "Text", &mut self.settings_view.ui_theme_form.text);
                swatch(ui, "Accent", &mut self.settings_view.ui_theme_form.accent);
                ui.end_row();
            });

        // The draft's own readability, live. Building ten colors by eye is
        // exactly where a 2.4:1 panel gets saved and selected without anyone
        // noticing until they try to read something on it.
        let draft = theme_palette::ChromePalette::from_config(&self.settings_view.ui_theme_form);
        let readings = theme_palette::chrome_contrast(&draft);
        ui.horizontal_wrapped(|ui| {
            ui.label(eframe::egui::RichText::new("This draft").small().strong());
            for reading in &readings {
                ui.separator();
                contrast_reading_ui(ui, reading);
            }
        });
        if let Some(worst) = theme_palette::weakest(&readings) {
            if !worst.grade.passes_body_text() {
                ui.label(
                    eframe::egui::RichText::new(worst.grade.advice())
                        .small()
                        .weak(),
                );
            }
        }
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            if ui.button("Save scheme").clicked() {
                let name = self.settings_view.ui_theme_form.name.trim().to_string();
                let clashes_with_builtin = crate::ui_prefs::UiTheme::ALL
                    .iter()
                    .any(|theme| theme.label() == name);
                if name.is_empty() {
                    self.notices.error("scheme name is required".to_string());
                } else if clashes_with_builtin {
                    self.notices
                        .error(format!("'{name}' is a built-in scheme; pick another name"));
                } else {
                    let mut theme = self.settings_view.ui_theme_form.clone();
                    theme.name = name.clone();
                    if let Some(existing) = self
                        .prefs
                        .custom_ui_themes
                        .iter_mut()
                        .find(|existing| existing.name == name)
                    {
                        *existing = theme;
                    } else {
                        self.prefs.custom_ui_themes.push(theme);
                    }
                    // Saving selects the scheme so the change is visible at once.
                    self.prefs.ui_theme_custom = Some(name);
                    self.settings_view.ui_theme_form =
                        crate::ui_prefs::CustomUiThemeConfig::default();
                    let _ = self.prefs.save();
                    self.notices.acknowledge_all();
                }
            }
            if ui.button("Reset form").clicked() {
                self.settings_view.ui_theme_form = crate::ui_prefs::CustomUiThemeConfig::default();
            }
        });
    }

    /// Import and export terminal color schemes as text.
    ///
    /// A text area rather than a file dialog, deliberately: there is no file
    /// picker in this application, a scheme is almost always *pasted* from a
    /// web page or a dotfile, and one buffer serving both directions means the
    /// box that just showed you a scheme is the box you paste the next one
    /// into. The formats and their error messages are
    /// [`crate::controllers::scheme_io`].
    pub(super) fn show_scheme_transfer(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::scheme_io;
        use eframe::egui::RichText;

        ui.add_space(8.0);
        ui.separator();
        ui.horizontal(|ui| {
            let label = if self.settings_view.scheme_transfer_open {
                "\u{25be} Import or export a scheme"
            } else {
                "\u{25b8} Import or export a scheme"
            };
            if ui
                .selectable_label(self.settings_view.scheme_transfer_open, label)
                .on_hover_text(
                    "Reads terminal.sexy JSON, Windows Terminal JSON, and Xresources. \
                     Writes terminal.sexy JSON, which this box and terminal.sexy's own \
                     editor both read back.",
                )
                .clicked()
            {
                self.settings_view.scheme_transfer_open = !self.settings_view.scheme_transfer_open;
            }
        });
        if !self.settings_view.scheme_transfer_open {
            return;
        }

        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Export the selected scheme")
                .on_hover_text("Fills the box below and copies it to the clipboard.")
                .clicked()
            {
                let custom: Vec<crate::term_render::TermTheme> = self
                    .prefs
                    .custom_themes
                    .iter()
                    .map(crate::ui_prefs::CustomThemeConfig::to_theme)
                    .collect();
                let theme = crate::term_render::theme_by_name(&self.prefs.terminal_theme, &custom);
                let rgb = |color: eframe::egui::Color32| [color.r(), color.g(), color.b()];
                let author = crate::collection_schemes::scheme_by_name(&theme.name)
                    .map(|scheme| scheme.author);
                let text = scheme_io::export_scheme(
                    &theme.name,
                    author,
                    rgb(theme.background),
                    rgb(theme.foreground),
                    &theme.ansi.map(rgb),
                );
                ui.output_mut(|out| out.copied_text = text.clone());
                self.settings_view.scheme_transfer = text;
                self.notices
                    .info(format!("copied '{}' to the clipboard", theme.name));
            }
            if ui
                .button("Paste from clipboard")
                .on_hover_text("Fills the box below without importing, so you can check it.")
                .clicked()
            {
                match Self::clipboard_text() {
                    Some(text) => self.settings_view.scheme_transfer = text,
                    None => self.notices.error("the clipboard is empty".to_string()),
                }
            }
            if ui
                .button("Import from the box")
                .on_hover_text("Saves it as a custom scheme and selects it.")
                .clicked()
            {
                self.import_scheme_from_transfer();
            }
            if !self.settings_view.scheme_transfer.is_empty() && ui.button("Clear").clicked() {
                self.settings_view.scheme_transfer.clear();
            }
        });
        ui.add_space(4.0);
        ui.add(
            eframe::egui::TextEdit::multiline(&mut self.settings_view.scheme_transfer)
                .code_editor()
                .desired_rows(6)
                .desired_width(f32::INFINITY)
                .hint_text(
                    "Paste a scheme here: terminal.sexy JSON, a Windows Terminal scheme, \
                     or Xresources lines like \"*.color0: #073642\".",
                ),
        );
        ui.label(
            RichText::new(
                "An imported scheme is saved under its own name, or a numbered one if that \
                 name is taken. Nothing built in is ever overwritten.",
            )
            .small()
            .weak(),
        );
    }

    /// Parse the transfer box and save what it holds as a custom scheme.
    ///
    /// Extracted from the button so the decision is one place: the failure path
    /// reports the parser's own message, which is written for whoever pasted
    /// the text, and the success path renames rather than overwriting.
    pub(super) fn import_scheme_from_transfer(&mut self) {
        use crate::controllers::scheme_io;

        let scheme = match scheme_io::parse_scheme(&self.settings_view.scheme_transfer) {
            Ok(scheme) => scheme,
            Err(problem) => {
                self.notices.error(problem);
                return;
            }
        };
        // Every name already in use, built-in and custom alike: a custom scheme
        // that shadowed a built-in name would make the built-in unreachable,
        // since both pickers resolve a scheme by name.
        let mut taken: Vec<String> = crate::term_render::builtin_themes()
            .iter()
            .map(|theme| theme.name.to_string())
            .collect();
        taken.extend(self.prefs.custom_themes.iter().map(|t| t.name.clone()));
        let name = scheme_io::unique_name(&scheme.name, &taken);
        let renamed = name != scheme.name.trim();
        self.prefs
            .custom_themes
            .push(scheme.to_config(name.clone()));
        // Selecting it is the point of importing it, and it makes the result
        // visible immediately rather than leaving the user to find it.
        self.prefs.terminal_theme = name.clone();
        let _ = self.prefs.save();
        let credit = match &scheme.author {
            Some(author) => format!(" by {author}"),
            None => String::new(),
        };
        if renamed {
            self.notices
                .info(format!("imported{credit} and named '{name}'"));
        } else {
            self.notices.info(format!("imported '{name}'{credit}"));
        }
    }

    pub(super) fn show_theme_editor(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::theme_palette;
        use eframe::egui::Grid;

        ui.weak(concat!(
            "Saved schemes join the built-ins in every scheme gallery and in ",
            "the terminal profiles. Edit copies an existing scheme into the ",
            "form; saving under the same name updates it."
        ));
        ui.horizontal_wrapped(|ui| {
            let selected = self.prefs.terminal_theme.clone();
            if ui
                .button(format!("Start from '{selected}'"))
                .on_hover_text(
                    "Copies the selected scheme's eighteen colors into the form under a \
                     new name, so a built-in can be used as a base without being changed.",
                )
                .clicked()
            {
                let custom: Vec<crate::term_render::TermTheme> = self
                    .prefs
                    .custom_themes
                    .iter()
                    .map(crate::ui_prefs::CustomThemeConfig::to_theme)
                    .collect();
                let theme = crate::term_render::theme_by_name(&selected, &custom);
                let rgb = |color: eframe::egui::Color32| [color.r(), color.g(), color.b()];
                let mut taken: Vec<String> = crate::term_render::builtin_themes()
                    .iter()
                    .map(|theme| theme.name.to_string())
                    .collect();
                taken.extend(self.prefs.custom_themes.iter().map(|t| t.name.clone()));
                self.settings_view.theme_form = crate::ui_prefs::CustomThemeConfig {
                    name: crate::controllers::scheme_io::unique_name(&selected, &taken),
                    foreground: rgb(theme.foreground),
                    background: rgb(theme.background),
                    ansi: theme.ansi.map(rgb),
                };
            }
        });
        ui.add_space(6.0);
        let mut remove: Option<usize> = None;
        let mut edit: Option<usize> = None;
        Grid::new("custom_themes")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                for (index, theme) in self.prefs.custom_themes.iter().enumerate() {
                    ui.label(&theme.name);
                    ui.horizontal(|ui| {
                        // A small swatch strip previews the scheme.
                        for color in [theme.foreground, theme.background]
                            .iter()
                            .chain(theme.ansi.iter().take(8))
                        {
                            let [r, g, b] = *color;
                            let (rect, _) = ui.allocate_exact_size(
                                eframe::egui::vec2(12.0, 12.0),
                                eframe::egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                rect,
                                2.0,
                                eframe::egui::Color32::from_rgb(r, g, b),
                            );
                        }
                    });
                    if ui.small_button("Edit").clicked() {
                        edit = Some(index);
                    }
                    if ui.small_button("Remove").clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
            });
        if let Some(index) = edit {
            self.settings_view.theme_form = self.prefs.custom_themes[index].clone();
        }
        if let Some(index) = remove {
            self.prefs.custom_themes.remove(index);
            let _ = self.prefs.save();
        }

        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(
                eframe::egui::TextEdit::singleline(&mut self.settings_view.theme_form.name)
                    .desired_width(140.0),
            );
            ui.label("Text");
            ui.color_edit_button_srgb(&mut self.settings_view.theme_form.foreground);
            ui.label("Background");
            ui.color_edit_button_srgb(&mut self.settings_view.theme_form.background);
        });
        ui.horizontal(|ui| {
            ui.label("ANSI 0-7 ");
            for color in &mut self.settings_view.theme_form.ansi[..8] {
                ui.color_edit_button_srgb(color);
            }
        });
        ui.horizontal(|ui| {
            ui.label("ANSI 8-15");
            for color in &mut self.settings_view.theme_form.ansi[8..] {
                ui.color_edit_button_srgb(color);
            }
        });
        // The draft's own readability. `terminal_contrast` also names the slots
        // that will vanish into this background, which is the failure users
        // describe as "my prompt disappeared".
        let report = theme_palette::terminal_contrast(
            self.settings_view.theme_form.background,
            self.settings_view.theme_form.foreground,
            &self.settings_view.theme_form.ansi,
        );
        let color = if report.text_grade.passes_body_text() {
            ui.visuals().weak_text_color()
        } else {
            eframe::egui::Color32::from_rgb(230, 160, 60)
        };
        ui.colored_label(color, format!("This draft \u{2014} {}", report.summary()))
            .on_hover_text(report.text_grade.advice());
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            if ui.button("Save scheme").clicked() {
                let name = self.settings_view.theme_form.name.trim().to_string();
                let clashes_with_builtin = crate::term_render::builtin_themes()
                    .iter()
                    .any(|theme| theme.name == name);
                if name.is_empty() {
                    self.notices.error("scheme name is required".to_string());
                } else if clashes_with_builtin {
                    self.notices
                        .error(format!("'{name}' is a built-in scheme; pick another name"));
                } else {
                    let mut theme = self.settings_view.theme_form.clone();
                    theme.name = name.clone();
                    if let Some(existing) = self
                        .prefs
                        .custom_themes
                        .iter_mut()
                        .find(|existing| existing.name == name)
                    {
                        *existing = theme;
                    } else {
                        self.prefs.custom_themes.push(theme);
                    }
                    self.settings_view.theme_form = crate::ui_prefs::CustomThemeConfig::default();
                    let _ = self.prefs.save();
                    self.notices.acknowledge_all();
                }
            }
            if ui.button("Reset form").clicked() {
                self.settings_view.theme_form = crate::ui_prefs::CustomThemeConfig::default();
            }
        });
    }
}
