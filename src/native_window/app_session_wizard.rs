//! The new/edit session wizard.

use super::*;

impl NativeWorkstationApp {
    /// The open workspace section, shown as a floating, scrollable pop-over
    /// window. Sections used to be the body of a tab, which meant a toolbar
    /// button that only switched section appeared to do nothing while a
    /// terminal was active. Escape or the window's close button dismisses it.
    /// Open the wizard on step one. Editing an existing session skips straight
    /// to its own kind's fields, since its type is already decided.
    pub(super) fn open_session_wizard(&mut self) {
        self.model.cancel_edit();
        self.model.form.clear();
        self.notices.acknowledge_all();
        self.sessions_view.wizard = Some(SessionWizardStep::ChooseKind);
    }

    /// Open the wizard on the field step for the session being edited.
    pub(super) fn open_session_wizard_for_edit(&mut self, name: &str) {
        match self.model.begin_edit(name) {
            Ok(()) => {
                self.notices.acknowledge_all();
                self.sessions_view.wizard =
                    Some(SessionWizardStep::Configure(self.model.form.kind));
            }
            Err(error) => self.notices.error(error),
        }
    }

    /// The new/edit-session wizard: a session-type chooser, then only the
    /// inputs that type actually uses. Which inputs those are comes from
    /// [`SessionKind::fields`], so the form cannot offer a box the launcher
    /// would ignore.
    pub(super) fn show_session_wizard(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, Grid, RichText, ScrollArea, Window};

        let Some(step) = self.sessions_view.wizard else {
            return;
        };
        let editing = self.model.editing().map(str::to_owned);
        let gradients = self.prefs.shaded();
        let mut open = true;
        let mut next_step = step;
        let mut close = false;
        let mut save = false;
        let dialog_id = eframe::egui::Id::unique("session-editor");
        // Where the keyboard goes when the editor opens or changes step; see
        // `dialog_focus::editor_focus`. Once per step, so Tab can move on.
        let focus = crate::controllers::dialog_focus::editor_focus(
            editing.is_some(),
            matches!(step, SessionWizardStep::Configure(_)),
        );
        let focused_step_id = dialog_id.with("focused-step");
        let focus_pending =
            ctx.data(|data| data.get_temp::<SessionWizardStep>(focused_step_id)) != Some(step);
        let mut focus_target: Option<eframe::egui::Response> = None;
        let mut first_tile: Option<eframe::egui::Response> = None;
        let mut tiles: Vec<eframe::egui::Response> = Vec::new();
        // Plain Enter in a one-line field saves, as in any dialog. Read
        // before the form is drawn: the field gives up focus on Enter.
        // The port-forward list is multi-line, and keeps Enter for new lines.
        let enter_in_field = ctx.input(|input| {
            input.modifiers.is_none() && input.key_pressed(eframe::egui::Key::Enter)
        }) && ctx.memory(|memory| memory.focused()).is_some_and(|id| {
            id != port_forwards_field_id()
                && eframe::egui::text_edit::TextEditState::load(ctx, id).is_some()
        });

        Window::new("Session settings")
            .collapsible(false)
            .resizable(true)
            .movable(true)
            .default_pos(ctx.content_rect().center())
            .pivot(Align2::CENTER_CENTER)
            .default_width(620.0)
            .default_height(560.0)
            .open(&mut open)
            .show(ctx, |ui| {
                // The type row stays visible on both steps so the choice can be
                // changed without backing out and losing what was typed.
                ui.horizontal_wrapped(|ui| {
                    for kind in SessionKind::ALL {
                        let selected = matches!(step, SessionWizardStep::Configure(active) if active == kind);
                        // Buttons rather than selectable labels: these are
                        // tiles the user is meant to press, and an idle
                        // `SelectableLabel` paints no background at all, so
                        // there would be no surface to raise.
                        let response = shiny_selectable_button(
                            ui,
                            eframe::egui::Button::new(
                                RichText::new(format!(
                                    "{}\n{}",
                                    session_kind_icon(kind),
                                    kind.label()
                                ))
                                .size(11.0),
                            )
                            .min_size([58.0, 52.0].into()),
                            selected,
                            gradients,
                        )
                        .on_hover_text(kind.description());
                        if first_tile.is_none() || selected {
                            first_tile = Some(response.clone());
                        }
                        tiles.push(response.clone());
                        // Editing keeps the saved session's type: changing it
                        // would silently discard fields the new kind drops.
                        if response.clicked() && editing.is_none() {
                            self.model.form.kind = kind;
                            // Prefill the conventional port for the new type,
                            // replacing any default carried over from the last
                            // choice rather than leaving a stale one.
                            self.model.form.port = kind
                                .default_port()
                                .map(|port| port.to_string())
                                .unwrap_or_default();
                            next_step = SessionWizardStep::Configure(kind);
                        }
                    }
                });
                if editing.is_some() {
                    ui.label(
                        RichText::new("A saved session keeps its type. Delete and recreate it to change type.")
                            .weak(),
                    );
                }
                ui.separator();
                ui.heading(session_wizard_heading(step, editing.as_deref()));

                let SessionWizardStep::Configure(kind) = step else {
                    ui.add_space(12.0);
                    ui.label(
                        "Pick a connection type above. The next step asks only for the settings that type uses.",
                    );
                    return;
                };
                ui.label(RichText::new(kind.description()).weak());
                ui.add_space(8.0);

                // Bounded so the Save row below stays on screen no matter how
                // many fields the chosen kind has.
                ScrollArea::vertical()
                    .max_height(340.0)
                    .auto_shrink([false, false])
                    .id_salt(("session-wizard", kind.label()))
                    .show(ui, |ui| {
                        Grid::new("session_wizard_form")
                            .num_columns(2)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                // Name, folder, tags, color and favorite apply
                                // to every kind; the rest come from the table.
                                ui.label("Name");
                                let name = ui.text_edit_singleline(&mut self.model.form.name);
                                ui.end_row();
                                let mut first_field = None;
                                for field in kind.fields() {
                                    let input = self.show_session_field(ui, *field);
                                    if first_field.is_none() {
                                        first_field = input;
                                    }
                                }
                                focus_target = match focus {
                                    crate::controllers::dialog_focus::EditorFocus::Name => {
                                        Some(name)
                                    }
                                    _ => first_field.or(Some(name)),
                                };
                                self.show_session_common_fields(ui);
                            });
                    });

                ui.separator();
                let blocking = session_form_blocking_fields(&self.model.form);
                ui.horizontal(|ui| {
                    let can_save = blocking.is_empty();
                    // Ctrl+Enter saves from anywhere in the form, as in most
                    // editors; plain Enter from a one-line field too.
                    let ctrl_enter = ui.input_mut(|input| {
                        input.consume_key(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::Enter)
                    });
                    if ui
                        .add_enabled(can_save, primary_button(ui.ctx(), "Save session"))
                        .on_hover_text("Save (Enter, or Ctrl+Enter from any field)")
                        .clicked()
                        || ((ctrl_enter || enter_in_field) && can_save)
                    {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    // Name the specific inputs still needed, rather than
                    // leaving a disabled button with no explanation.
                    if !can_save {
                        ui.label(
                            RichText::new(format!("Still needed: {}", blocking.join(", "))).weak(),
                        );
                    }
                });
            });

        // Arrows move along the type tiles. The focused tile keeps them from
        // egui's own arrow navigation, which jumps to whatever is nearest on
        // screen, the window behind included.
        if let Some(at) = tiles.iter().position(eframe::egui::Response::has_focus) {
            ctx.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    tiles[at].id,
                    eframe::egui::EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: false,
                    },
                )
            });
            let (forward, back) = ctx.input(|input| {
                use eframe::egui::Key;
                (
                    input.key_pressed(Key::ArrowRight) || input.key_pressed(Key::ArrowDown),
                    input.key_pressed(Key::ArrowLeft) || input.key_pressed(Key::ArrowUp),
                )
            });
            if forward || back {
                let next = crate::controllers::dialog_focus::tile_step(at, forward, tiles.len());
                tiles[next].request_focus();
            }
        }
        if focus_pending {
            let target = match focus {
                crate::controllers::dialog_focus::EditorFocus::TypeTiles => first_tile,
                _ => focus_target,
            };
            if let Some(target) = target {
                // The first time, this also notes who had the keyboard, to
                // give it back on close.
                dialog_take_keyboard(dialog_id, &target);
                target.request_focus();
                ctx.data_mut(|data| data.insert_temp(focused_step_id, step));
            }
        }
        if dialog_escape(ctx) {
            open = false;
        }

        if save {
            let edited_session = self.model.editing().map(str::to_owned);
            match self.model.save_form() {
                Ok(saved) => {
                    self.select_saved_session(edited_session.as_deref(), saved);
                    // Cleared first: what the invalidation says (an edit it
                    // had to set aside) is news, not stale.
                    self.notices.acknowledge_all();
                    if let Some(session_name) = edited_session.as_deref() {
                        self.invalidate_saved_session_bindings(Some(session_name));
                    }
                    close = true;
                }
                Err(error) => self.notices.error(error),
            }
        }
        if close {
            open = false;
        }
        if !open {
            self.sessions_view.wizard = None;
            self.model.cancel_edit();
            ctx.data_mut(|data| data.remove::<SessionWizardStep>(focused_step_id));
            self.dialog_give_keyboard_back(ctx, dialog_id);
        } else if next_step != step {
            self.sessions_view.wizard = Some(next_step);
        }
    }

    /// The session editor's Remote files inputs: the protocol, and for FTP
    /// and FTPS the endpoint and login they use instead of the SSH session's.
    pub(super) fn show_transfer_fields(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::sessions::TransferProtocol;
        let transfer = &mut self.model.form.transfer;
        let combo = with_caret(
            ui.ctx(),
            eframe::egui::ComboBox::from_id_salt("session-file-transfer")
                .selected_text(transfer.protocol.label())
                .width(280.0),
        )
        .show_ui(ui, |ui| {
            for protocol in TransferProtocol::ALL {
                ui.selectable_value(&mut transfer.protocol, protocol, protocol.label());
            }
        });
        let at = TransferProtocol::ALL
            .iter()
            .position(|protocol| *protocol == transfer.protocol);
        if let Some(i) = combo_arrow_keys(&combo.response, at, TransferProtocol::ALL.len()) {
            transfer.protocol = TransferProtocol::ALL[i];
        }
        if transfer.protocol == TransferProtocol::Sftp {
            return;
        }
        let hint = |text: &str| eframe::egui::RichText::new(text).weak();
        ui.horizontal(|ui| {
            ui.label("host");
            ui.add(
                eframe::egui::TextEdit::singleline(&mut transfer.host)
                    .hint_text("this session's")
                    .desired_width(150.0),
            );
            ui.label("port");
            ui.add(
                eframe::egui::TextEdit::singleline(&mut transfer.port)
                    .hint_text(if transfer.implicit_tls { "990" } else { "21" })
                    .desired_width(50.0),
            );
        });
        ui.horizontal(|ui| {
            ui.label("login");
            ui.add(
                eframe::egui::TextEdit::singleline(&mut transfer.username)
                    .hint_text("this session's username")
                    .desired_width(150.0),
            );
        });
        if transfer.protocol == TransferProtocol::Ftps {
            checkbox(
                ui,
                &mut transfer.implicit_tls,
                "implicit TLS (port 990) instead of AUTH TLS",
            );
        }
        ui.label(hint(
            "The FTP password is asked for when the files are first opened, and kept in \
             the desktop keyring if you choose. The SSH login is never used for it.",
        ));
        if let Some(warning) =
            crate::controllers::remote_transfer::insecurity_warning(transfer.protocol)
        {
            ui.colored_label(eframe::egui::Color32::from_rgb(230, 160, 60), warning);
        }
    }

    /// Render one wizard input. A required field is marked so the user can see
    /// what the Save button is waiting on.
    /// Returns the field's text input, when it has one, so the editor can
    /// put the keyboard there.
    pub(super) fn show_session_field(
        &mut self,
        ui: &mut eframe::egui::Ui,
        field: SessionField,
    ) -> Option<eframe::egui::Response> {
        let mut input: Option<eframe::egui::Response> = None;
        let required = self.model.form.kind.requires(field);
        let label = session_field_label(field);
        if required {
            ui.label(format!("{label} *"));
        } else {
            ui.label(label);
        }
        match field {
            SessionField::Host => {
                input = Some(ui.text_edit_singleline(&mut self.model.form.host));
            }
            SessionField::Port => {
                input = Some(ui.text_edit_singleline(&mut self.model.form.port));
            }
            SessionField::Username => {
                input = Some(ui.text_edit_singleline(&mut self.model.form.username));
            }
            SessionField::AuthMethod => {
                session_choice(
                    ui,
                    "session-auth",
                    &mut self.model.form.auth_method,
                    AUTH_METHOD_CHOICES,
                );
            }
            SessionField::IdentityFile => {
                input = Some(ui.text_edit_singleline(&mut self.model.form.identity_file));
            }
            SessionField::CredentialRef => {
                input = Some(ui.text_edit_singleline(&mut self.model.form.credential_ref));
            }
            SessionField::RemoteDirectory => {
                input = Some(ui.text_edit_singleline(&mut self.model.form.remote_directory));
            }
            SessionField::JumpHost => {
                ui.vertical(|ui| {
                    input = Some(ui.text_edit_singleline(&mut self.model.form.jump_host));
                    // Sized to fit under the host box: at their default width
                    // the pair ran past the dialog's edge.
                    ui.horizontal(|ui| {
                        ui.label("user");
                        ui.add(
                            eframe::egui::TextEdit::singleline(&mut self.model.form.jump_username)
                                .desired_width(120.0),
                        );
                        ui.label("port");
                        ui.add(
                            eframe::egui::TextEdit::singleline(&mut self.model.form.jump_port)
                                .desired_width(50.0),
                        );
                    });
                });
            }
            SessionField::Keepalive => {
                input = Some(ui.text_edit_singleline(&mut self.model.form.keepalive_seconds));
            }
            SessionField::X11 => {
                session_choice(
                    ui,
                    "session-x11",
                    &mut self.model.form.x11_forwarding,
                    X11_CHOICES,
                );
            }
            SessionField::FileTransfer => {
                ui.vertical(|ui| self.show_transfer_fields(ui));
            }
            SessionField::AgentForwarding => {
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
            }
            SessionField::Compression => {
                checkbox(
                    ui,
                    &mut self.model.form.compression,
                    "compress transport (-C), for slow links",
                );
            }
            SessionField::PortForwards => {
                ui.vertical(|ui| {
                    ui.add(
                        eframe::egui::TextEdit::multiline(&mut self.model.form.port_forwards)
                            .id(port_forwards_field_id())
                            .hint_text("local 8080 localhost 80\ndynamic 1080")
                            .desired_rows(3),
                    )
                    .on_hover_text(
                        "One per line: local|remote [ADDRESS:]PORT HOST PORT, or \
                         dynamic [ADDRESS:]PORT. Without an address a forward listens on \
                         127.0.0.1, this computer only.",
                    );
                    show_forward_feedback(
                        ui,
                        &self.model.form.port_forwards,
                        self.model.form.name.trim(),
                    );
                    checkbox(
                        ui,
                        &mut self.model.form.start_tunnel_at_launch,
                        "start these as a tunnel when OpenXterm launches",
                    );
                });
            }
            SessionField::Device => {
                ui.text_edit_singleline(&mut self.model.form.device)
                    .on_hover_text("For example /dev/ttyUSB0");
            }
            SessionField::Baud => {
                ui.text_edit_singleline(&mut self.model.form.baud)
                    .on_hover_text("Blank leaves the console tool's own default");
            }
            SessionField::Command => {
                let hint = if self.model.form.kind == SessionKind::Ssh {
                    "Run on the remote host on connect, e.g. htop or tmux attach. Blank opens your shell"
                } else {
                    "Blank runs your login shell"
                };
                ui.text_edit_singleline(&mut self.model.form.command)
                    .on_hover_text(hint);
            }
            SessionField::KeepShellAfterCommand => {
                checkbox(
                    ui,
                    &mut self.model.form.keep_shell_after_command,
                    "keep a shell open when it ends",
                );
            }
            SessionField::WorkingDirectory => {
                ui.text_edit_singleline(&mut self.model.form.working_directory)
                    .on_hover_text("Blank starts where OpenXterm was launched from");
            }
            SessionField::TerminalProfile => {
                self.show_terminal_profile_picker(ui);
            }
        }
        ui.end_row();
        input
    }

    /// The organizational fields every kind carries: folder, tags, color and
    /// the favorite pin. These are OpenXterm's own bookkeeping rather than
    /// connection settings, so they are not part of `SessionKind::fields`.
    pub(super) fn show_session_common_fields(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::RichText;

        ui.label("Folder");
        ui.text_edit_singleline(&mut self.model.form.folder);
        ui.end_row();
        ui.label("Color");
        ui.horizontal(|ui| {
            let mut custom = self.model.form.color.is_some();
            let mut rgb = self.model.form.color.unwrap_or([80, 140, 200]);
            if checkbox(ui, &mut custom, "custom").changed() {
                self.model.form.color = custom.then_some(rgb);
            }
            if custom && ui.color_edit_button_srgb(&mut rgb).changed() {
                self.model.form.color = Some(rgb);
            }
        });
        ui.end_row();
        ui.label("Tags (comma separated)");
        ui.text_edit_singleline(&mut self.model.form.tags);
        ui.end_row();
        ui.label("Favorite");
        checkbox(
            ui,
            &mut self.model.form.favorite,
            "pin to top of its folder",
        );
        ui.end_row();
        if let Some(error) = self.notices.current_message() {
            ui.label(RichText::new("Error").strong());
            ui.label(RichText::new(error).color(eframe::egui::Color32::LIGHT_RED));
            ui.end_row();
        }
    }

    /// Terminal-profile combo box, shared by the wizard and the session form.
    pub(super) fn show_terminal_profile_picker(&mut self, ui: &mut eframe::egui::Ui) {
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
    }
}

/// The session form's multi-line port-forward list, which keeps plain Enter
/// for new lines rather than saving.
fn port_forwards_field_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("session-wizard-port-forwards")
}
