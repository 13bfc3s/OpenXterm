//! The SSH sessions window.

use super::*;

impl NativeWorkstationApp {
    pub(super) fn show_ssh_sessions(&mut self, ui: &mut eframe::egui::Ui) {
        self.ssh_saved_sessions(ui);
        self.ssh_host_key_checks(ui);
        self.ssh_session_import_export(ui);
        self.ssh_known_hosts(ui);
        self.ssh_session_editor(ui);
    }

    /// The saved sessions, one row each with its actions.
    pub(super) fn ssh_saved_sessions(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{Grid, RichText};
        let names = self.model.session_names();
        if names.is_empty() {
            ui.label(RichText::new("No saved sessions yet.").italics());
        } else {
            Grid::new("saved_sessions")
                .num_columns(4)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    for name in names {
                        let (target, tags) = self
                            .model
                            .session(&name)
                            .map(|profile| {
                                (
                                    format!("{}:{}", profile.destination(), profile.port),
                                    profile.tags.join(", "),
                                )
                            })
                            .unwrap_or_default();
                        ui.label(RichText::new(&name).strong());
                        ui.label(target);
                        ui.label(tags);
                        ui.horizontal(|ui| {
                            if ui.button("Connect").clicked() {
                                self.open_session_terminal(&name);
                            }
                            if ui.button("Edit").clicked() {
                                if let Err(error) = self.model.begin_edit(&name) {
                                    self.notices.error(error);
                                }
                            }
                            if ui.button("Duplicate").clicked() {
                                if let Err(error) = self.model.duplicate_session(&name) {
                                    self.notices.error(error);
                                }
                            }
                            if ui
                                .button("Check key")
                                .on_hover_text(concat!(
                                    "Scan the host's SSH key before connecting and compare ",
                                    "it against known_hosts (match / first contact / CHANGED)"
                                ))
                                .clicked()
                            {
                                let ctx = ui.ctx().clone();
                                self.check_session_host_key(&ctx, &name);
                            }
                            if ui
                                .add_enabled(
                                    !self.x11_tests.running.contains(&name),
                                    eframe::egui::Button::new("Test X11"),
                                )
                                .on_hover_text(concat!(
                                    "Check that this server forwards X11: whether it allows ",
                                    "forwarding, has xauth, and sets DISPLAY"
                                ))
                                .clicked()
                            {
                                self.test_session_x11(&name);
                            }
                            if ui.button("Delete").clicked() {
                                self.sessions_view.pending_delete = Some(name.clone());
                            }
                        });
                        ui.end_row();
                    }
                });
        }
    }

    /// Host key check results, with trust for a first contact.
    pub(super) fn ssh_host_key_checks(&mut self, ui: &mut eframe::egui::Ui) {
        if !self.host_keys.checks.is_empty() {
            ui.add_space(8.0);
            ui.heading("Host key checks");
            let mut clear = false;
            // (session, host, port, algorithm, key) for a first-contact
            // key the user chose to trust.
            let mut trust: Option<(String, String, u16, String, String)> = None;
            for (session, state) in self.host_keys.checks.iter() {
                match state {
                    crate::controllers::ssh_launch::HostKeyCheckView::Pending => {
                        ui.label(format!("{session}: scanning\u{2026}"));
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(200));
                    }
                    crate::controllers::ssh_launch::HostKeyCheckView::Complete(Err(error)) => {
                        ui.colored_label(
                            eframe::egui::Color32::from_rgb(220, 90, 90),
                            format!("{session}: {error}"),
                        );
                    }
                    crate::controllers::ssh_launch::HostKeyCheckView::Complete(Ok(outcome)) => {
                        let report = &outcome.report;
                        for state in report {
                            use crate::host_keys::HostKeyState;
                            let (color, text) = match state {
                                HostKeyState::Known { record } => (
                                    eframe::egui::Color32::from_rgb(110, 190, 110),
                                    format!(
                                        "\u{2714} {session}: {} matches known_hosts ({})",
                                        record.algorithm, record.fingerprint
                                    ),
                                ),
                                HostKeyState::Unknown { presented } => (
                                    eframe::egui::Color32::from_rgb(230, 160, 60),
                                    format!(
                                        "\u{26a0} {session}: first contact - {} not in known_hosts; verify {} out of band before trusting",
                                        presented.algorithm, presented.fingerprint
                                    ),
                                ),
                                HostKeyState::Changed { known, presented } => (
                                    eframe::egui::Color32::from_rgb(220, 90, 90),
                                    format!(
                                        "\u{26a0} {session}: HOST KEY CHANGED for {} - known {}, presented {}. Do not connect unless you expected a rekey.",
                                        presented.algorithm, known.fingerprint, presented.fingerprint
                                    ),
                                ),
                                HostKeyState::Rejected { record } => (
                                    eframe::egui::Color32::from_rgb(220, 90, 90),
                                    format!(
                                        "\u{26a0} {session}: previously rejected key ({})",
                                        record.fingerprint
                                    ),
                                ),
                            };
                            ui.horizontal(|ui| {
                                ui.colored_label(color, text);
                                // A first-contact key can be trusted in
                                // place once its fingerprint is verified.
                                if let HostKeyState::Unknown { presented } = state {
                                    if let Some((algorithm, key)) = outcome
                                        .keys
                                        .iter()
                                        .find(|(algorithm, _)| *algorithm == presented.algorithm)
                                    {
                                        if ui
                                            .small_button("Trust key")
                                            .on_hover_text(concat!(
                                                "Write this key to known_hosts. Only do this ",
                                                "after verifying the fingerprint out of band."
                                            ))
                                            .clicked()
                                        {
                                            trust = Some((
                                                session.to_string(),
                                                outcome.host.clone(),
                                                outcome.port,
                                                algorithm.clone(),
                                                key.clone(),
                                            ));
                                        }
                                    }
                                }
                            });
                        }
                    }
                }
            }
            if ui.small_button("Clear results").clicked() {
                clear = true;
            }
            if clear {
                self.host_keys.checks.clear();
            }
            if let Some((session, host, port, algorithm, key)) = trust {
                match self
                    .model
                    .trust_scanned_host_key(&host, port, &algorithm, &key)
                {
                    Ok(()) => {
                        // Re-scan so the result flips to a green match.
                        let ctx = ui.ctx().clone();
                        self.check_session_host_key(&ctx, &session);
                        self.notices.acknowledge_all();
                    }
                    Err(error) => self.notices.error(error),
                }
            }
        }
    }

    /// Import and export of the sessions file.
    pub(super) fn ssh_session_import_export(&mut self, ui: &mut eframe::egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Import/export file");
            ui.text_edit_singleline(&mut self.sessions_view.transfer_path);
            if ui.button("Export sessions").clicked() {
                match self
                    .model
                    .export_sessions(&self.sessions_view.transfer_path)
                {
                    Ok(()) => self.notices.acknowledge_all(),
                    Err(error) => self.notices.error(error),
                }
            }
            if ui.button("Import sessions").clicked() {
                match self
                    .model
                    .import_sessions(&self.sessions_view.transfer_path)
                {
                    Ok(()) => {
                        self.notices.acknowledge_all();
                        self.invalidate_saved_session_bindings(None);
                    }
                    Err(error) => self.notices.error(error),
                }
            }
            if ui
                .button("Import ~/.ssh/config")
                .on_hover_text("Add sessions from your OpenSSH client config Host entries")
                .clicked()
            {
                match self.model.import_ssh_config() {
                    Ok(()) => {
                        self.notices.acknowledge_all();
                        self.invalidate_saved_session_bindings(None);
                    }
                    Err(error) => self.notices.error(error),
                }
            }
            if ui
                .button("Import MobaXterm sessions")
                .on_hover_text(
                    "Add sessions from a MobaXterm .mxtsessions export or MobaXterm.ini \
                     named in the field to the left. Passwords are not imported.",
                )
                .clicked()
            {
                let path = self.sessions_view.transfer_path.clone();
                match self.model.import_mobaxterm_sessions(&path) {
                    Ok(looks) => {
                        let mut adopted = false;
                        for look in &looks {
                            adopted |= self.prefs.adopt_terminal_look(look);
                        }
                        if adopted {
                            let _ = self.prefs.save();
                        }
                        self.notices.acknowledge_all();
                        self.invalidate_saved_session_bindings(None);
                    }
                    Err(error) => self.notices.error(error),
                }
            }
            if ui
                .button("Export for MobaXterm")
                .on_hover_text(
                    "Write the sessions to the file named to the left as a .mxtsessions \
                     file, for MobaXterm's \"Import sessions from file\". Port forwards, \
                     tags and colours stay behind; no passwords are written.",
                )
                .clicked()
            {
                let path = self.sessions_view.transfer_path.clone();
                match self.model.export_mobaxterm_sessions(&path) {
                    Ok(()) => self.notices.acknowledge_all(),
                    Err(error) => self.notices.error(error),
                }
            }
        });
    }

    /// The known_hosts entries, collapsed by default.
    pub(super) fn ssh_known_hosts(&mut self, ui: &mut eframe::egui::Ui) {
        ui.add_space(8.0);
        eframe::egui::CollapsingHeader::new("Known hosts")
            .default_open(false)
            .show(ui, |ui| {
                let entries = self.model.known_hosts();
                if entries.is_empty() {
                    ui.label("No known_hosts entries found.");
                } else {
                    let mut request_removal: Option<String> = None;
                    eframe::egui::Grid::new("known_hosts")
                        .num_columns(4)
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label(eframe::egui::RichText::new("Host").strong());
                            ui.label(eframe::egui::RichText::new("Type").strong());
                            ui.label(eframe::egui::RichText::new("Fingerprint").strong());
                            ui.label("");
                            ui.end_row();
                            for entry in &entries {
                                let host = match &entry.marker {
                                    Some(marker) => format!("{} {}", marker, entry.hosts),
                                    None => entry.hosts.clone(),
                                };
                                ui.label(host);
                                ui.label(&entry.algorithm);
                                ui.label(
                                    eframe::egui::RichText::new(&entry.fingerprint).monospace(),
                                );
                                // Hashed entries cannot be matched (or
                                // removed) by host name.
                                if entry.hosts != "(hashed)" {
                                    if ui
                                        .small_button("Remove")
                                        .on_hover_text(concat!(
                                            "Remove this host's entries after a ",
                                            "legitimate host-key change; the previous ",
                                            "file is kept as known_hosts.old"
                                        ))
                                        .clicked()
                                    {
                                        request_removal = Some(entry.hosts.clone());
                                    }
                                } else {
                                    ui.label("");
                                }
                                ui.end_row();
                            }
                        });
                    if request_removal.is_some() {
                        self.sessions_view.pending_known_host_removal = request_removal;
                    }
                    if let Some(hosts) = self.sessions_view.pending_known_host_removal.clone() {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                eframe::egui::Color32::from_rgb(230, 160, 60),
                                format!(
                                    "\u{26a0} Remove all entries for '{hosts}'? Only do this \
                                     after a legitimate host-key change - the next connect \
                                     re-prompts for trust."
                                ),
                            );
                            if ui.button("Remove entries").clicked() {
                                // Remove each pattern the entry listed
                                // (e.g. "web1,web1.example.com").
                                let mut removed = 0;
                                for pattern in hosts.split(',').map(str::trim) {
                                    match self.model.remove_known_host_entries(pattern) {
                                        Ok(count) => removed += count,
                                        Err(error) => self.notices.error(error),
                                    }
                                }
                                if removed == 0 && self.notices.is_quiet() {
                                    self.notices
                                        .error(format!("no known_hosts entries matched '{hosts}'"));
                                }
                                self.sessions_view.pending_known_host_removal = None;
                            }
                            if ui.button("Keep").clicked() {
                                self.sessions_view.pending_known_host_removal = None;
                            }
                        });
                    }
                }
            });
    }

    /// The session editor and its Save/Cancel.
    pub(super) fn ssh_session_editor(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::Grid;
        ui.add_space(16.0);
        ui.separator();
        match self.model.editing() {
            Some(name) => ui.heading(format!("Edit session '{name}'")),
            None => ui.heading("New SSH session"),
        };
        Grid::new("session_form")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut self.model.form.name);
                ui.end_row();
                ui.label("Host");
                ui.text_edit_singleline(&mut self.model.form.host);
                ui.end_row();
                ui.label("Port");
                ui.text_edit_singleline(&mut self.model.form.port);
                ui.end_row();
                ui.label("Username");
                ui.text_edit_singleline(&mut self.model.form.username);
                ui.end_row();
                ui.label("Auth method (agent, identity, password)");
                ui.text_edit_singleline(&mut self.model.form.auth_method);
                ui.end_row();
                ui.label("Identity file (optional)");
                ui.text_edit_singleline(&mut self.model.form.identity_file);
                ui.end_row();
                ui.label("Credential reference (for password auth)");
                ui.text_edit_singleline(&mut self.model.form.credential_ref);
                ui.end_row();
                ui.label("Remote start directory (optional, for SFTP browser)");
                ui.text_edit_singleline(&mut self.model.form.remote_directory);
                ui.end_row();
                ui.label("Jump host (optional)");
                ui.text_edit_singleline(&mut self.model.form.jump_host);
                ui.end_row();
                ui.label("Jump host username");
                ui.text_edit_singleline(&mut self.model.form.jump_username);
                ui.end_row();
                ui.label("Jump host port (default 22)");
                ui.text_edit_singleline(&mut self.model.form.jump_port);
                ui.end_row();
                ui.label("Folder (optional)");
                ui.text_edit_singleline(&mut self.model.form.folder);
                ui.end_row();
                ui.label("Tab color (optional)");
                ui.horizontal(|ui| {
                    // A custom color tints both this session's sidebar button
                    // and its terminal tab; clearing it inherits the group.
                    let mut custom = self.model.form.color.is_some();
                    let mut rgb = self.model.form.color.unwrap_or([80, 140, 200]);
                    if checkbox(ui, &mut custom, "custom").changed() {
                        self.model.form.color = custom.then_some(rgb);
                    }
                    if custom {
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            self.model.form.color = Some(rgb);
                        }
                    } else {
                        ui.weak("inherits group color");
                    }
                });
                ui.end_row();
                ui.label("Tags (comma-separated)");
                ui.text_edit_singleline(&mut self.model.form.tags);
                ui.end_row();
                ui.label("Favorite");
                checkbox(
                    ui,
                    &mut self.model.form.favorite,
                    "pin to top of its folder",
                );
                ui.end_row();
                ui.label("Terminal profile (optional)");
                let selected_profile = if self.model.form.terminal_profile.trim().is_empty() {
                    "(global settings)".to_string()
                } else {
                    self.model.form.terminal_profile.clone()
                };
                let combo = with_caret(
                    ui.ctx(),
                    eframe::egui::ComboBox::from_id_salt("session-terminal-profile")
                        .selected_text(selected_profile),
                )
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.model.form.terminal_profile.trim().is_empty(),
                            "(global settings)",
                        )
                        .clicked()
                    {
                        self.model.form.terminal_profile.clear();
                    }
                    for profile in &self.prefs.terminal_profiles {
                        let selected = self.model.form.terminal_profile == profile.name;
                        if ui.selectable_label(selected, &profile.name).clicked() {
                            self.model.form.terminal_profile = profile.name.clone();
                        }
                    }
                });
                if let Some(i) = combo_arrow_keys(
                    &combo.response,
                    if self.model.form.terminal_profile.trim().is_empty() {
                        Some(0)
                    } else {
                        self.prefs
                            .terminal_profiles
                            .iter()
                            .position(|profile| profile.name == self.model.form.terminal_profile)
                            .map(|at| at + 1)
                    },
                    self.prefs.terminal_profiles.len() + 1,
                ) {
                    self.model.form.terminal_profile = i
                        .checked_sub(1)
                        .map(|at| self.prefs.terminal_profiles[at].name.clone())
                        .unwrap_or_default();
                }
                ui.end_row();
                ui.label("Keepalive seconds (optional)");
                ui.text_edit_singleline(&mut self.model.form.keepalive_seconds);
                ui.end_row();
                ui.label("X11 forwarding (off, untrusted, trusted)");
                ui.text_edit_singleline(&mut self.model.form.x11_forwarding);
                ui.end_row();
                ui.label("Agent forwarding");
                checkbox(
                    ui,
                    &mut self.model.form.agent_forwarding,
                    "forward local SSH agent (-A)",
                )
                .on_hover_text(concat!(
                    "\u{26a0} While the session is open, a root user on the ",
                    "remote host can use your forwarded agent to ",
                    "authenticate as you. Enable only for hosts you trust."
                ));
                ui.end_row();
                ui.label("Compression");
                checkbox(
                    ui,
                    &mut self.model.form.compression,
                    "compress transport (-C), for slow links",
                );
                ui.end_row();
                ui.label("Port forwards").on_hover_text(
                    "One per line: local|remote [ADDRESS:]PORT HOST PORT, or \
                         dynamic [ADDRESS:]PORT. Without an address a forward listens \
                         on 127.0.0.1, this computer only.",
                );
                ui.vertical(|ui| {
                    ui.add(
                        eframe::egui::TextEdit::multiline(&mut self.model.form.port_forwards)
                            .hint_text("local 8080 localhost 80\ndynamic 1080")
                            .desired_rows(3),
                    );
                    show_forward_feedback(
                        ui,
                        &self.model.form.port_forwards,
                        self.model.form.name.trim(),
                    );
                });
                ui.end_row();
            });
        ui.horizontal(|ui| {
            if ui.button("Save session").clicked() {
                let edited_session = self.model.editing().map(str::to_owned);
                match self.model.save_form() {
                    Ok(saved) => {
                        self.select_saved_session(edited_session.as_deref(), saved);
                        // Cleared first: what the invalidation says (an edit
                        // it had to set aside) is news, not stale.
                        self.notices.acknowledge_all();
                        if let Some(session_name) = edited_session.as_deref() {
                            self.invalidate_saved_session_bindings(Some(session_name));
                        }
                    }
                    Err(error) => self.notices.error(error),
                }
            }
            if self.model.editing().is_some() && ui.button("Cancel").clicked() {
                self.model.cancel_edit();
            }
        });
    }
}
