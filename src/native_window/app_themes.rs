//! Theme and scheme editors.

use super::*;

impl NativeWorkstationApp {
    /// The custom window schemes in Settings: the ones saved, and a form that
    /// builds one with color pickers instead of hand-editing prefs.json.
    pub(super) fn show_ui_theme_editor(
        &mut self,
        ui: &mut eframe::egui::Ui,
        ctx: SettingsPageContext,
    ) {
        use eframe::egui::RichText;

        setting_row(ui, ctx, "Custom window schemes", |ui| {
            let drawer = SettingsDrawer::WindowSchemeForm;
            let opened = drawer_button(ui, &mut self.settings_view.drawer, drawer, "New scheme");
            // A new one, not the saved scheme last edited. A draft that was
            // never saved is kept.
            let name = &self.settings_view.ui_theme_form.name;
            if opened && self.prefs.custom_ui_themes.iter().any(|t| t.name == *name) {
                self.settings_view.ui_theme_form = Default::default();
            }
        });
        if self.settings_view.drawer == Some(SettingsDrawer::WindowSchemeForm) {
            setting_body(ui, |ui| self.ui_theme_form(ui));
        }
        let mut remove: Option<usize> = None;
        let mut edit: Option<usize> = None;
        for (index, theme) in self.prefs.custom_ui_themes.iter().enumerate() {
            let colors = [
                theme.background,
                theme.panel,
                theme.widget,
                theme.accent,
                theme.text,
            ];
            item_row(
                ui,
                &theme.name,
                |ui| {
                    let base = if theme.dark { "Dark" } else { "Light" };
                    ui.label(RichText::new(base).small().weak());
                },
                |ui| {
                    if ui.button("Remove").clicked() {
                        remove = Some(index);
                    }
                    if ui.button("Edit").clicked() {
                        edit = Some(index);
                    }
                    swatches_ui(ui, &colors);
                },
            );
        }
        if let Some(index) = edit {
            self.settings_view.ui_theme_form = self.prefs.custom_ui_themes[index].clone();
            self.settings_view.drawer = Some(SettingsDrawer::WindowSchemeForm);
        }
        if let Some(index) = remove {
            let removed = self.prefs.custom_ui_themes.remove(index);
            // Deselect a removed scheme so the UI reverts to its preset.
            if self.prefs.ui_theme_custom.as_deref() == Some(removed.name.as_str()) {
                self.prefs.ui_theme_custom = None;
            }
            let _ = self.prefs.save();
        }
    }

    fn ui_theme_form(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::theme_palette;

        ui.weak(
            "Saving under a name you already used updates that scheme. Saving also selects it.",
        );
        // Ten colors is a lot to pick by hand, and the derivation that builds
        // the nineteen imported schemes' chrome works on any scheme at all - so
        // it is offered as a starting point rather than reserved for the
        // bundled ones. This is what "make the window match my terminal" was.
        ui.horizontal_wrapped(|ui| {
            let scheme_name = self.prefs.terminal_theme.clone();
            if ui
                .button(format!("Start from '{scheme_name}'"))
                .on_hover_text(concat!(
                    "Works out all ten colors from the terminal scheme you use: ",
                    "its background and text, and its most colorful bright color ",
                    "as the accent. They go into the form below, not saved, so ",
                    "you can adjust them first."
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
                        &format!("{scheme_name} window"),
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
                        chrome_palette_in(self.prefs.look(), theme, self.render.system_dark)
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

        let form = &mut self.settings_view.ui_theme_form;
        settings_form(ui, "custom-window-scheme", |ui| {
            ui.label("Name");
            form_field(ui, &mut form.name, "");
            ui.end_row();
            ui.label("Dark");
            ui.horizontal(|ui| {
                toggle_ui(ui, &mut form.dark, "Dark");
                ui.weak("Shadows and scrollbars for a dark background");
            });
            ui.end_row();
        });
        ui.add_space(6.0);
        // Four to a line where they fit, two where they do not.
        let mut colors = [
            ("Background", &mut form.background),
            ("Panels", &mut form.panel),
            ("Text fields", &mut form.inset),
            ("Striped rows", &mut form.striped),
            ("Buttons", &mut form.widget),
            ("Button, hovered", &mut form.widget_hover),
            ("Button, pressed", &mut form.widget_active),
            ("Outlines", &mut form.outline),
            ("Text", &mut form.text),
            ("Accent", &mut form.accent),
        ];
        let columns = if ui.available_width() < 560.0 { 2 } else { 4 };
        eframe::egui::Grid::new("custom-window-scheme-colors")
            .num_columns(columns)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                for line in colors.chunks_mut(columns) {
                    for (label, color) in line {
                        ui.horizontal(|ui| {
                            ui.color_edit_button_srgb(color);
                            ui.label(*label);
                        });
                    }
                    ui.end_row();
                }
            });
        ui.add_space(4.0);

        // The draft's own readability, live. Building ten colors by eye is
        // exactly where a 2.4:1 panel gets saved and selected without anyone
        // noticing until they try to read something on it.
        let draft = theme_palette::ChromePalette::from_config(&self.settings_view.ui_theme_form);
        chrome_contrast_ui(ui, "This draft", &draft);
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
                    self.settings_view.drawer = None;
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
    pub(super) fn show_scheme_transfer(
        &mut self,
        ui: &mut eframe::egui::Ui,
        ctx: SettingsPageContext,
    ) {
        setting_row(ui, ctx, "Import or export a color scheme", |ui| {
            let drawer = SettingsDrawer::SchemeTransfer;
            drawer_button(ui, &mut self.settings_view.drawer, drawer, "Open");
        });
        if self.settings_view.drawer == Some(SettingsDrawer::SchemeTransfer) {
            setting_body(ui, |ui| self.scheme_transfer_form(ui));
        }
    }

    fn scheme_transfer_form(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::scheme_io;
        use eframe::egui::RichText;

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
                copy_text(ui.ctx(), text.clone());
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

    /// The custom terminal schemes in Settings: the ones saved, and the form
    /// that builds one.
    pub(super) fn show_theme_editor(
        &mut self,
        ui: &mut eframe::egui::Ui,
        ctx: SettingsPageContext,
    ) {
        setting_row(ui, ctx, "Custom terminal schemes", |ui| {
            let drawer = SettingsDrawer::TerminalSchemeForm;
            let opened = drawer_button(ui, &mut self.settings_view.drawer, drawer, "New scheme");
            let name = &self.settings_view.theme_form.name;
            if opened && self.prefs.custom_themes.iter().any(|t| t.name == *name) {
                self.settings_view.theme_form = Default::default();
            }
        });
        if self.settings_view.drawer == Some(SettingsDrawer::TerminalSchemeForm) {
            setting_body(ui, |ui| self.terminal_theme_form(ui));
        }
        let mut remove: Option<usize> = None;
        let mut edit: Option<usize> = None;
        for (index, theme) in self.prefs.custom_themes.iter().enumerate() {
            let mut colors = vec![theme.foreground, theme.background];
            colors.extend(theme.ansi.iter().take(8));
            item_row(
                ui,
                &theme.name,
                |ui| swatches_ui(ui, &colors),
                |ui| {
                    if ui.button("Remove").clicked() {
                        remove = Some(index);
                    }
                    if ui.button("Edit").clicked() {
                        edit = Some(index);
                    }
                },
            );
        }
        if let Some(index) = edit {
            self.settings_view.theme_form = self.prefs.custom_themes[index].clone();
            self.settings_view.drawer = Some(SettingsDrawer::TerminalSchemeForm);
        }
        if let Some(index) = remove {
            self.prefs.custom_themes.remove(index);
            let _ = self.prefs.save();
        }
    }

    fn terminal_theme_form(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::theme_palette;

        ui.weak("Saving under a name you already used updates that scheme.");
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
        settings_form(ui, "custom-terminal-scheme", |ui| {
            let form = &mut self.settings_view.theme_form;
            ui.label("Name");
            form_field(ui, &mut form.name, "");
            ui.end_row();
            ui.label("Text");
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut form.foreground);
                ui.label("on");
                ui.color_edit_button_srgb(&mut form.background);
            });
            ui.end_row();
            let (normal, bright) = form.ansi.split_at_mut(8);
            for (label, colors) in [("ANSI 0-7", normal), ("ANSI 8-15", bright)] {
                ui.label(label);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for color in colors {
                        ui.color_edit_button_srgb(color);
                    }
                });
                ui.end_row();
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
        terminal_contrast_ui(ui, &report, "This draft: ");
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
                    self.settings_view.drawer = None;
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
