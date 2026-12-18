//! Network tools, port forwarding, X11 diagnostics.

use super::*;

impl NativeWorkstationApp {
    /// Run a validated network diagnostic in a new embedded terminal tab.
    pub(super) fn run_network_tool(&mut self, tool: NetworkTool) {
        match network_tool_argv(
            tool,
            &self.connect.network_target,
            &self.connect.network_port,
        ) {
            Ok(argv) => {
                if let Some(missing) = crate::launchers::missing_network_tool(
                    &argv,
                    std::env::var_os("PATH").as_deref(),
                ) {
                    self.notices.error(missing);
                    return;
                }
                let title = format!("{} {}", argv[0], self.connect.network_target.trim());
                self.open_terminal_tab(&title, argv);
            }
            Err(error) => self.notices.error(error),
        }
    }

    pub(super) fn show_port_forwarding(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::port_forwards::{exposure_warning, Carrier};
        use crate::controllers::tunnel_supervisor::{tunnel_status_text, TunnelState};
        use eframe::egui::{Color32, RichText};

        let sessions: Vec<(String, Vec<PortForward>, bool)> = self
            .model
            .sessions_with_port_forwards()
            .into_iter()
            .filter_map(|(name, _)| {
                let profile = self.model.session(&name)?;
                Some((
                    name,
                    profile.port_forwards.clone(),
                    profile.start_tunnel_at_launch,
                ))
            })
            .collect();
        if sessions.is_empty() {
            ui.label(concat!(
                "No saved session has port forwards yet. Edit a session in SSH Sessions ",
                "and add forwards such as 'local 8080 localhost 80' or 'dynamic 1080'; ",
                "they appear here to start, stop and watch."
            ));
            return;
        }
        let now = std::time::Instant::now();
        let mut action: Option<(String, TunnelAction)> = None;
        let mut stop: Option<String> = None;
        let mut at_launch: Option<(String, bool)> = None;
        let mut confirmed: Option<(String, TunnelAction)> = None;
        let mut cancel_confirm = false;
        for (name, forwards, mut marked) in sessions {
            let state = self.tunnels.supervisor.state(&name).cloned();
            let wanted = !matches!(state, None | Some(TunnelState::Stopped));
            use crate::controllers::status_cues::{tunnel_cue, TunnelStatus};
            let (light, status) = match &state {
                Some(TunnelState::Running { since })
                    if now.saturating_duration_since(*since)
                        >= crate::controllers::port_forwards::SETTLE =>
                {
                    (Color32::from_rgb(110, 190, 110), TunnelStatus::Up)
                }
                Some(
                    TunnelState::Running { .. } | TunnelState::Pending | TunnelState::Starting,
                ) => (Color32::from_rgb(220, 170, 60), TunnelStatus::Connecting),
                Some(TunnelState::Retrying { .. }) => {
                    (Color32::from_rgb(220, 90, 90), TunnelStatus::Down)
                }
                None | Some(TunnelState::Stopped) => {
                    (Color32::from_rgb(130, 130, 130), TunnelStatus::Stopped)
                }
            };
            let light_cue = tunnel_cue(status);
            let warnings: Vec<String> = forwards
                .iter()
                .filter_map(|forward| exposure_warning(forward, &name))
                .collect();
            let stale = self.tunnels.processes.get(&name).is_some_and(|process| {
                self.model
                    .tunnel_argv(&name)
                    .is_ok_and(|argv| argv != process.argv)
            });
            let carrier = match &state {
                Some(TunnelState::Running { since }) => {
                    Carrier::Tunnel(now.saturating_duration_since(*since))
                }
                Some(TunnelState::Pending | TunnelState::Starting) => {
                    Carrier::Tunnel(std::time::Duration::ZERO)
                }
                _ => Carrier::Exited,
            };
            let statuses: Vec<Option<crate::controllers::port_forwards::ForwardStatus>> = forwards
                .iter()
                .map(|forward| {
                    wanted.then(|| {
                        let carried = self.tunnels.processes.get(&name).is_none_or(|process| {
                            crate::controllers::port_forwards::carried_by(&process.argv, forward)
                        });
                        if carried {
                            self.forward_status(forward, carrier)
                        } else {
                            crate::controllers::port_forwards::ForwardStatus::AwaitingRestart
                        }
                    })
                })
                .collect();
            eframe::egui::Frame::group(ui.style())
                .inner_margin(eframe::egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        // Shape and word as well as color: the state reads
                        // without telling green from red.
                        ui.label(
                            RichText::new(format!("{} {}", light_cue.glyph, light_cue.text))
                                .color(light),
                        );
                        ui.label(RichText::new(&name).strong());
                        ui.add_space(8.0);
                        if wanted {
                            if ui
                                .button("Stop")
                                .on_hover_text("Close this tunnel and stop reconnecting it")
                                .clicked()
                            {
                                stop = Some(name.clone());
                            }
                            if ui
                                .button("Restart")
                                .on_hover_text(
                                    "Close the connection and open it again with the \
                                     session's current settings",
                                )
                                .clicked()
                            {
                                action = Some((name.clone(), TunnelAction::Restart));
                            }
                        } else if ui
                            .button("Start")
                            .on_hover_text(
                                "Bring these forwards up without a terminal, and reconnect \
                                 them if the connection drops",
                            )
                            .clicked()
                        {
                            action = Some((name.clone(), TunnelAction::Start));
                        }
                        if ui
                            .add_enabled(!wanted, eframe::egui::Button::new("Open terminal"))
                            .on_hover_text("Open a terminal on this session, carrying its forwards")
                            .on_disabled_hover_text(
                                "The tunnel already carries these forwards. Stop it first, \
                                 or open the session from the sidebar without them.",
                            )
                            .clicked()
                        {
                            action = Some((name.clone(), TunnelAction::Connect));
                        }
                        let at_launch_box = ui.checkbox(&mut marked, "Start when OpenXterm opens");
                        // Said where it is set, not only at the next launch.
                        let at_launch_box = if warnings.is_empty() {
                            at_launch_box
                        } else {
                            at_launch_box.on_hover_text(
                                "Not at launch while other computers could use this tunnel: \
                                 it is held back with a notice, to be started here.",
                            )
                        };
                        if at_launch_box.changed() {
                            at_launch = Some((name.clone(), marked));
                        }
                    });
                    let status = tunnel_status_text(state.as_ref(), now);
                    let status_color = if matches!(state, Some(TunnelState::Retrying { .. })) {
                        Color32::from_rgb(220, 90, 90)
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.add(
                        eframe::egui::Label::new(
                            RichText::new(format!("Tunnel: {status}")).color(status_color),
                        )
                        .wrap(),
                    );
                    if stale {
                        ui.colored_label(
                            Color32::from_rgb(220, 170, 60),
                            "The session's settings changed since this tunnel started. \
                             Restart it to apply them.",
                        );
                    }
                    eframe::egui::Grid::new(("forwards", &name))
                        .num_columns(2)
                        .spacing([16.0, 2.0])
                        .show(ui, |ui| {
                            for (forward, status) in forwards.iter().zip(&statuses) {
                                ui.label(RichText::new(forward_text(forward)).monospace());
                                match status {
                                    Some(status) => {
                                        let color = if status.is_fault() {
                                            Color32::from_rgb(220, 90, 90)
                                        } else if status.is_good() {
                                            Color32::from_rgb(110, 190, 110)
                                        } else {
                                            ui.visuals().weak_text_color()
                                        };
                                        ui.colored_label(color, status.label());
                                    }
                                    None => {
                                        ui.weak("");
                                    }
                                }
                                ui.end_row();
                            }
                        });
                    for warning in &warnings {
                        ui.add(
                            eframe::egui::Label::new(
                                RichText::new(format!("\u{26a0} {warning}"))
                                    .color(Color32::from_rgb(220, 170, 60)),
                            )
                            .wrap(),
                        );
                    }
                    if let Some((pending, pending_action)) = &self.tunnels.exposure_confirm {
                        if *pending == name {
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(
                                        "Other computers will be able to use this tunnel.",
                                    )
                                    .strong(),
                                );
                                if ui.button(pending_action.confirm_label()).clicked() {
                                    confirmed = Some((name.clone(), *pending_action));
                                }
                                if ui.button("Cancel").clicked() {
                                    cancel_confirm = true;
                                }
                            });
                        }
                    }
                });
            ui.add_space(6.0);
            if let Some((requested, requested_action)) = action.take() {
                if warnings.is_empty() {
                    confirmed = Some((requested, requested_action));
                } else {
                    self.tunnels.exposure_confirm = Some((requested, requested_action));
                }
            }
        }
        if cancel_confirm {
            self.tunnels.exposure_confirm = None;
        }
        if let Some(name) = stop {
            self.tunnels.exposure_confirm = None;
            self.stop_tunnel(&name);
        }
        if let Some((name, marked)) = at_launch {
            if let Err(error) = self.model.set_tunnel_at_launch(&name, marked) {
                self.notices.error(error);
            }
        }
        if let Some((name, confirmed_action)) = confirmed {
            self.tunnels.exposure_confirm = None;
            match confirmed_action {
                TunnelAction::Start => self.start_tunnel(&name),
                TunnelAction::Restart => {
                    self.stop_tunnel(&name);
                    self.start_tunnel(&name);
                }
                TunnelAction::Connect => self.open_session_terminal(&name),
            }
        }

        self.show_terminal_forwards(ui);
        // Keep the probes and timers fresh while the window is open.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
    }

    /// The status of `forward` carried by `carrier`, testing its listener
    /// when there is one to test and the carrier is up.
    pub(super) fn forward_status(
        &mut self,
        forward: &PortForward,
        carrier: crate::controllers::port_forwards::Carrier,
    ) -> crate::controllers::port_forwards::ForwardStatus {
        use crate::controllers::port_forwards::{forward_status, probe_address, Carrier};
        let listening = match (forward.kind(), carrier) {
            (PortForwardKind::Remote, _) | (_, Carrier::Exited) => None,
            _ => probe_address(forward)
                .map(|address| self.probe_listener(address, forward.bind_port())),
        };
        forward_status(forward, carrier, listening)
    }

    /// Cached test of whether `address:port` accepts connections, refreshed
    /// after two seconds so status stays live without a connection attempt
    /// per frame.
    pub(super) fn probe_listener(&mut self, address: std::net::IpAddr, port: u16) -> bool {
        let now = std::time::Instant::now();
        if let Some((listening, at)) = self.tunnels.probes.get(&(address, port)) {
            if now.duration_since(*at) < std::time::Duration::from_secs(2) {
                return *listening;
            }
        }
        let listening = crate::tunnels::port_is_listening(address, port);
        self.tunnels
            .probes
            .insert((address, port), (listening, now));
        listening
    }

    /// Forwards carried by open terminal tabs, which the tunnel cards above
    /// do not cover: a session opened with forwards brings them up in its
    /// own `ssh`.
    pub(super) fn show_terminal_forwards(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::port_forwards::Carrier;
        use eframe::egui::{Color32, Grid, RichText};

        // Collect first: probing (&mut self) cannot happen while tabs and
        // the model are borrowed.
        let mut rows: Vec<(String, PortForward, bool)> = Vec::new();
        for tab in &self.terminal_tabs {
            let origins = self.terminals.origins_for(&tab.bound());
            for (pane_index, name) in session_pane_indices(&origins) {
                let running = tab
                    .bound()
                    .get(pane_index)
                    .and_then(|id| self.terminals.get_mut(*id))
                    .is_some_and(|pane| pane.is_running());
                let Some(session) = self.model.session(name) else {
                    continue;
                };
                for forward in &session.port_forwards {
                    rows.push((name.to_string(), forward.clone(), running));
                }
            }
        }
        if rows.is_empty() {
            return;
        }
        ui.add_space(6.0);
        ui.heading("Forwards in open terminals");
        let statuses: Vec<_> = rows
            .iter()
            .map(|(_, forward, running)| {
                let carrier = if *running {
                    Carrier::Terminal
                } else {
                    Carrier::Exited
                };
                self.forward_status(forward, carrier)
            })
            .collect();
        Grid::new("terminal_forwards")
            .num_columns(3)
            .spacing([16.0, 2.0])
            .striped(true)
            .show(ui, |ui| {
                for ((name, forward, _), status) in rows.iter().zip(statuses) {
                    ui.label(name);
                    ui.label(RichText::new(forward_text(forward)).monospace());
                    let color = if status.is_fault() {
                        Color32::from_rgb(220, 90, 90)
                    } else if status.is_good() {
                        Color32::from_rgb(110, 190, 110)
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.colored_label(color, status.label());
                    ui.end_row();
                }
            });
    }

    pub(super) fn show_x11_diagnostics(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::x11::{DisplayKind, FindingLevel};
        use eframe::egui::Color32;

        let diagnostics = self.model.x11_display_diagnostics();
        eframe::egui::Grid::new("x11_env")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label("DISPLAY");
                ui.label(
                    eframe::egui::RichText::new(
                        diagnostics.display.as_deref().unwrap_or("(not set)"),
                    )
                    .monospace(),
                );
                ui.end_row();
                ui.label("XAUTHORITY");
                ui.label(
                    eframe::egui::RichText::new(
                        diagnostics
                            .xauthority
                            .as_deref()
                            .unwrap_or("(default ~/.Xauthority)"),
                    )
                    .monospace(),
                );
                ui.end_row();
                ui.label("Session");
                ui.label(format!("{:?}", diagnostics.session));
                ui.end_row();
                ui.label("Display kind");
                let kind = match diagnostics.display_kind {
                    DisplayKind::Unset => "unset",
                    DisplayKind::Local => "local X server",
                    DisplayKind::SshForwarded => "SSH-forwarded",
                    DisplayKind::DirectRemote => "direct remote (TCP)",
                    DisplayKind::Malformed => "malformed",
                };
                ui.label(kind);
                ui.end_row();
            });
        ui.add_space(6.0);
        if diagnostics.findings.is_empty() {
            ui.label("No display diagnostics to report.");
        }
        for finding in &diagnostics.findings {
            let (icon, color) = match finding.level {
                FindingLevel::Ok => ("\u{2714}", Color32::from_rgb(110, 190, 110)),
                FindingLevel::Info => ("\u{2139}", Color32::from_rgb(150, 170, 210)),
                FindingLevel::Warn => ("\u{26a0}", Color32::from_rgb(230, 160, 60)),
            };
            ui.colored_label(color, format!("{icon} {}", finding.message));
        }

        ui.add_space(12.0);
        ui.heading("Remote desktop helpers");
        ui.label(concat!(
            "Launch an installed VNC viewer or RDP client against a host. ",
            "The client's output opens in an embedded terminal tab; its ",
            "window appears on your desktop."
        ));
        eframe::egui::Grid::new("remote_desktop")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Host (host or host:port)");
                ui.text_edit_singleline(&mut self.connect.remote_desktop_target);
                ui.end_row();
                ui.label("Username (RDP only, optional)");
                ui.text_edit_singleline(&mut self.connect.remote_desktop_user);
                ui.end_row();
            });
        ui.horizontal(|ui| {
            if ui.button("Open VNC viewer").clicked() {
                let tools = available_vnc_tools();
                match vnc_viewer_argv(&self.connect.remote_desktop_target, &tools) {
                    Ok(argv) => {
                        let title = format!("VNC {}", self.connect.remote_desktop_target.trim());
                        self.open_terminal_tab(&title, argv);
                    }
                    Err(error) => self.notices.error(error),
                }
            }
            if ui.button("Open RDP client").clicked() {
                let tools = available_rdp_tools();
                match rdp_client_argv(
                    &self.connect.remote_desktop_target,
                    &self.connect.remote_desktop_user,
                    &tools,
                ) {
                    Ok(argv) => {
                        let title = format!("RDP {}", self.connect.remote_desktop_target.trim());
                        self.open_terminal_tab(&title, argv);
                    }
                    Err(error) => self.notices.error(error),
                }
            }
        });
    }

    pub(super) fn show_local_terminal(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::Grid;

        ui.horizontal(|ui| {
            if ui.button("Open local shell tab").clicked() {
                self.open_local_terminal();
            }
            if self.persistence.terminal_workspace.has_restore_offer() {
                let count = self.persistence.terminal_workspace.restore_count();
                if ui
                    .button(format!("Restore last workspace ({count} tabs)"))
                    .on_hover_text(concat!(
                        "Reopen the terminal tabs (local shells, SSH sessions, ",
                        "SFTP terminals) that were open when OpenXterm last exited"
                    ))
                    .clicked()
                {
                    self.restore_workspace();
                }
            }
            ui.label("Profile");
            let selected_label = self
                .settings_view
                .selected_profile
                .clone()
                .unwrap_or_else(|| "(default)".to_string());
            let combo = eframe::egui::ComboBox::from_id_source("local-profile")
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.settings_view.selected_profile.is_none(),
                            "(default)",
                        )
                        .clicked()
                    {
                        self.settings_view.selected_profile = None;
                    }
                    for profile in &self.prefs.terminal_profiles {
                        let selected =
                            self.settings_view.selected_profile.as_deref() == Some(&profile.name);
                        if ui.selectable_label(selected, &profile.name).clicked() {
                            self.settings_view.selected_profile = Some(profile.name.clone());
                        }
                    }
                });
            if let Some(i) = combo_arrow_keys(
                &combo.response,
                match &self.settings_view.selected_profile {
                    None => Some(0),
                    Some(name) => self
                        .prefs
                        .terminal_profiles
                        .iter()
                        .position(|profile| &profile.name == name)
                        .map(|at| at + 1),
                },
                self.prefs.terminal_profiles.len() + 1,
            ) {
                self.settings_view.selected_profile = i
                    .checked_sub(1)
                    .map(|at| self.prefs.terminal_profiles[at].name.clone());
            }
        });

        ui.add_space(12.0);
        ui.heading("Serial console");
        Grid::new("serial_console").num_columns(2).show(ui, |ui| {
            ui.label("Device");
            ui.text_edit_singleline(&mut self.connect.serial_device);
            ui.end_row();
            ui.label("Baud (default 115200)");
            ui.text_edit_singleline(&mut self.connect.serial_baud);
            ui.end_row();
        });
        if ui.button("Open serial console").clicked() {
            let tools = available_serial_tools();
            match serial_console_argv(
                &self.connect.serial_device,
                &self.connect.serial_baud,
                &tools,
            ) {
                Ok(argv) => {
                    let title = format!("serial {}", self.connect.serial_device.trim());
                    self.open_terminal_tab(&title, argv);
                }
                Err(error) => self.notices.error(error),
            }
        }
    }

    pub(super) fn show_network_tools(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::Grid;

        Grid::new("network_tools").num_columns(2).show(ui, |ui| {
            ui.label("Host or address");
            ui.text_edit_singleline(&mut self.connect.network_target);
            ui.end_row();
            ui.label("Port (for port check)");
            ui.text_edit_singleline(&mut self.connect.network_port);
            ui.end_row();
        });
        ui.horizontal(|ui| {
            for tool in [
                NetworkTool::Ping,
                NetworkTool::DnsLookup,
                NetworkTool::TraceRoute,
                NetworkTool::Whois,
                NetworkTool::PortCheck,
            ] {
                if ui.button(tool.label()).clicked() {
                    self.run_network_tool(tool);
                }
            }
        });

        ui.add_space(12.0);
        ui.heading("Telnet (insecure)");
        ui.colored_label(
            eframe::egui::Color32::from_rgb(230, 160, 60),
            concat!(
                "\u{26a0} Telnet is unencrypted: everything you type - ",
                "including passwords - crosses the network in plaintext. ",
                "Use it only for lab gear and legacy devices that offer ",
                "nothing better; prefer SSH everywhere else."
            ),
        );
        eframe::egui::Grid::new("telnet_console")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Host");
                ui.text_edit_singleline(&mut self.connect.telnet_host);
                ui.end_row();
                ui.label("Port (default 23)");
                ui.text_edit_singleline(&mut self.connect.telnet_port);
                ui.end_row();
            });
        if ui.button("Open telnet session (insecure)").clicked() {
            if !telnet_available() {
                self.notices
                    .error("telnet client not found: install the 'telnet' package".to_string());
            } else {
                match telnet_argv(&self.connect.telnet_host, &self.connect.telnet_port) {
                    Ok(argv) => {
                        let title =
                            format!("telnet {} (insecure)", self.connect.telnet_host.trim());
                        self.open_terminal_tab(&title, argv);
                    }
                    Err(error) => self.notices.error(error),
                }
            }
        }

        ui.add_space(12.0);
        ui.heading("rlogin / raw socket (insecure)");
        ui.colored_label(
            eframe::egui::Color32::from_rgb(230, 160, 60),
            concat!(
                "\u{26a0} rlogin and raw TCP sockets are unencrypted and ",
                "unauthenticated. Use them only for legacy equipment and ",
                "protocol debugging; prefer SSH for anything sensitive."
            ),
        );
        eframe::egui::Grid::new("rlogin_rawsocket")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Host");
                ui.text_edit_singleline(&mut self.connect.insecure_host);
                ui.end_row();
                ui.label("Username (rlogin, optional)");
                ui.text_edit_singleline(&mut self.connect.insecure_user);
                ui.end_row();
                ui.label("Port (raw socket)");
                ui.text_edit_singleline(&mut self.connect.insecure_port);
                ui.end_row();
            });
        ui.horizontal(|ui| {
            if ui.button("Open rlogin session (insecure)").clicked() {
                if !rlogin_available() {
                    self.notices.error(
                        "rlogin client not found: install the 'rsh-client' package".to_string(),
                    );
                } else {
                    match rlogin_argv(&self.connect.insecure_host, &self.connect.insecure_user) {
                        Ok(argv) => {
                            let title =
                                format!("rlogin {} (insecure)", self.connect.insecure_host.trim());
                            self.open_terminal_tab(&title, argv);
                        }
                        Err(error) => self.notices.error(error),
                    }
                }
            }
            if ui.button("Open raw socket (insecure)").clicked() {
                if !raw_socket_available() {
                    self.notices.error(
                        "netcat not found: install the 'netcat-openbsd' package".to_string(),
                    );
                } else {
                    match raw_socket_argv(&self.connect.insecure_host, &self.connect.insecure_port)
                    {
                        Ok(argv) => {
                            let title = format!(
                                "raw {}:{} (insecure)",
                                self.connect.insecure_host.trim(),
                                self.connect.insecure_port.trim()
                            );
                            self.open_terminal_tab(&title, argv);
                        }
                        Err(error) => self.notices.error(error),
                    }
                }
            }
        });
    }

    pub(super) fn show_secure_credentials(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{Grid, RichText, TextEdit};

        ui.heading("Desktop keyring credential manager");
        ui.label(concat!(
            "Choose a saved password-auth session with a keyring:// reference. ",
            "Secrets are written to the desktop keyring and are never saved ",
            "in the session profile."
        ));
        Grid::new("credential_draft")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Session");
                ui.text_edit_singleline(&mut self.connect.credential.session_name);
                ui.end_row();
                ui.label("Password / passphrase");
                ui.add(TextEdit::singleline(&mut self.connect.credential.secret).password(true));
                ui.end_row();
            });
        ui.horizontal(|ui| {
            if ui.button("Store in keyring").clicked() {
                self.store_credential();
            }
            if ui.button("Delete stored credential").clicked() {
                self.delete_credential();
            }
        });
        if !self.connect.credential.secret.is_empty() {
            ui.label(
                RichText::new("Secret is only held in this form until stored or cleared.")
                    .italics(),
            );
        }
    }
}
