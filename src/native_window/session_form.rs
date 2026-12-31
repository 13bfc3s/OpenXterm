//! The session editor form and its validation.

use super::*;

/// Editable fields backing the "new SSH session" form.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SessionForm {
    pub name: String,
    /// Which connection type is being edited. Drives which inputs the wizard
    /// shows ([`SessionKind::fields`]) and which the profile keeps on save.
    pub kind: SessionKind,
    pub host: String,
    pub port: String,
    pub username: String,
    pub auth_method: String,
    pub identity_file: String,
    pub credential_ref: String,
    pub remote_directory: String,
    pub jump_host: String,
    pub jump_username: String,
    pub jump_port: String,
    pub folder: String,
    /// Optional per-session sRGB accent color (`None` inherits the group).
    pub color: Option<[u8; 3]>,
    pub tags: String,
    pub favorite: bool,
    pub keepalive_seconds: String,
    pub x11_forwarding: String,
    pub agent_forwarding: bool,
    pub compression: bool,
    pub port_forwards: String,
    /// Named terminal profile ([`crate::ui_prefs::TerminalProfileConfig`])
    /// applied to this session's terminal tabs; blank means the global
    /// appearance settings.
    pub terminal_profile: String,
    /// [`SessionKind::Local`]: command line to run instead of the login shell.
    pub command: String,
    pub keep_shell_after_command: bool,
    /// [`SessionKind::Ssh`]: bring the port forwards up when OpenXterm starts.
    pub start_tunnel_at_launch: bool,
    /// [`SessionKind::Local`]: directory to start the shell in.
    pub working_directory: String,
    /// [`SessionKind::Serial`]: console device path.
    pub device: String,
    /// [`SessionKind::Serial`]: line speed.
    pub baud: String,
    /// SSH and SFTP: how the Remote files pane reaches the files.
    pub transfer: crate::controllers::remote_transfer::TransferForm,
}

pub(super) fn parse_session_tags(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for tag in text.split(',').map(str::trim).filter(|tag| !tag.is_empty()) {
        if !tags
            .iter()
            .any(|saved: &String| saved.eq_ignore_ascii_case(tag))
        {
            tags.push(tag.to_string());
        }
    }
    tags
}

pub(super) fn default_keyring_reference(session_name: &str) -> CredentialRef {
    let mut slug = String::new();
    let mut previous_was_separator = false;
    for character in session_name.trim().chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
            previous_was_separator = false;
        } else if !previous_was_separator && !slug.is_empty() {
            slug.push('-');
            previous_was_separator = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        slug.push_str("session");
    }
    CredentialRef::new(format!("keyring://openxterm/{slug}"))
}

impl SessionForm {
    /// Build a session profile from the form fields.
    pub fn to_profile(&self) -> Result<SessionProfile, String> {
        self.apply_to(&SessionProfile::ssh("", "", ""))
    }

    /// Overwrite `base`'s form-editable fields, keeping everything else
    /// (jump-host authentication details) intact.
    pub fn apply_to(&self, base: &SessionProfile) -> Result<SessionProfile, String> {
        let port: u16 = if self.port.trim().is_empty() {
            match self.kind.default_port() {
                Some(default) => default,
                // A kind with no conventional port has to be told one rather
                // than silently dialing 0. `required_fields` lists Port for
                // exactly those kinds.
                None if self.kind.requires(SessionField::Port) => {
                    return Err(format!("{} needs a port", self.kind.label()))
                }
                None => 22,
            }
        } else {
            self.port
                .trim()
                .parse()
                .map_err(|_| format!("invalid port '{}'", self.port.trim()))?
        };

        let mut profile = base.clone();
        profile.kind = self.kind;
        profile.name = session_form_name(self).to_string();
        profile.host = self.host.trim().to_string();
        profile.username = self.username.trim().to_string();
        profile.port = port;
        profile.favorite = self.favorite;
        let folder = self.folder.trim();
        profile.folder = (!folder.is_empty()).then(|| folder.to_string());
        profile.color = self.color;
        profile.tags = parse_session_tags(&self.tags);
        let terminal_profile = self.terminal_profile.trim();
        profile.terminal_profile =
            (!terminal_profile.is_empty()).then(|| terminal_profile.to_string());

        let jump_host = self.jump_host.trim();
        let jump_username = self.jump_username.trim();
        let jump_port = self.jump_port.trim();
        profile.jump_host =
            if jump_host.is_empty() && jump_username.is_empty() && jump_port.is_empty() {
                None
            } else {
                if jump_host.is_empty() {
                    return Err("jump host address is required".to_string());
                }
                if jump_username.is_empty() {
                    return Err("jump host username is required".to_string());
                }
                let port = if jump_port.is_empty() {
                    22
                } else {
                    jump_port
                        .parse::<u16>()
                        .ok()
                        .filter(|port| *port > 0)
                        .ok_or_else(|| format!("invalid jump host port '{jump_port}'"))?
                };
                let mut jump =
                    base.jump_host.as_deref().cloned().unwrap_or_else(|| {
                        SessionProfile::ssh("jump host", jump_host, jump_username)
                    });
                jump.name = format!("{} jump host", profile.name);
                jump.host = jump_host.to_string();
                jump.username = jump_username.to_string();
                jump.port = port;
                Some(Box::new(jump))
            };

        let keepalive = self.keepalive_seconds.trim();
        profile.keepalive_seconds = if keepalive.is_empty() {
            None
        } else {
            Some(
                keepalive
                    .parse::<u16>()
                    .ok()
                    .filter(|seconds| *seconds > 0)
                    .ok_or_else(|| format!("invalid keepalive seconds '{keepalive}'"))?,
            )
        };

        profile.x11_forwarding = match self.x11_forwarding.trim().to_ascii_lowercase().as_str() {
            "" | "off" | "none" => None,
            "untrusted" | "x" => Some(X11ForwardingMode::Untrusted),
            "trusted" | "y" => Some(X11ForwardingMode::Trusted),
            other => {
                return Err(format!(
                    "invalid X11 mode '{other}': use off, untrusted, or trusted"
                ))
            }
        };

        profile.agent_forwarding = self.agent_forwarding;
        profile.compression = self.compression;
        profile.file_transfer = if self.kind.fields().contains(&SessionField::FileTransfer) {
            crate::controllers::remote_transfer::settings_from_form(
                &self.transfer,
                &base.file_transfer,
                &profile.name,
            )?
        } else {
            crate::sessions::FileTransfer::default()
        };

        profile.port_forwards =
            crate::controllers::port_forwards::parse_forward_lines(&self.port_forwards)?;

        let identity_file = self.identity_file.trim();
        let credential_ref = self.credential_ref.trim();
        let remote_directory = self.remote_directory.trim();
        profile.remote_directory = if remote_directory.is_empty() {
            None
        } else {
            Some(
                RemotePath::new(remote_directory)
                    .map_err(|_| "invalid remote SFTP start directory".to_string())?
                    .as_str()
                    .to_string(),
            )
        };
        match self.auth_method.trim().to_ascii_lowercase().as_str() {
            "password" => {
                profile.auth_method = AuthMethod::Password;
                profile.identity_file = None;
                profile.credential_ref = if credential_ref.is_empty() {
                    Some(default_keyring_reference(&profile.name))
                } else {
                    Some(CredentialRef::new(credential_ref))
                };
            }
            "identity" | "identityfile" | "identity_file" => {
                if identity_file.is_empty() {
                    return Err("identity file is required for identity auth".to_string());
                }
                profile.auth_method = AuthMethod::IdentityFile;
                profile.identity_file = Some(identity_file.to_string());
                profile.credential_ref = None;
            }
            _ if !identity_file.is_empty() => {
                profile.auth_method = AuthMethod::IdentityFile;
                profile.identity_file = Some(identity_file.to_string());
                profile.credential_ref = None;
            }
            _ => {
                profile.auth_method = AuthMethod::Agent;
                profile.identity_file = None;
                profile.credential_ref = None;
            }
        }

        let command = self.command.trim();
        profile.command = (!command.is_empty()).then(|| command.to_string());
        profile.keep_shell_after_command = self.keep_shell_after_command;
        profile.start_tunnel_at_launch = self.start_tunnel_at_launch;
        let working_directory = self.working_directory.trim();
        profile.working_directory =
            (!working_directory.is_empty()).then(|| working_directory.to_string());
        let device = self.device.trim();
        profile.device = (!device.is_empty()).then(|| device.to_string());
        let baud = self.baud.trim();
        profile.baud = if baud.is_empty() {
            None
        } else {
            Some(
                baud.parse::<u32>()
                    .ok()
                    .filter(|baud| *baud > 0)
                    .ok_or_else(|| format!("invalid baud rate '{baud}'"))?,
            )
        };

        // Drop anything this kind does not use before validating, so switching
        // a session's type cannot leave a stale endpoint or an ignored SSH
        // option behind on disk.
        profile.normalize_for_kind();

        profile
            .validate()
            .map_err(|errors| format!("invalid session: {errors:?}"))?;
        Ok(profile)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// How a saved session should be opened, chosen by its [`SessionKind`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SessionLaunch {
    /// Run `argv` in an embedded terminal tab, optionally starting in `cwd`.
    Terminal {
        argv: Vec<String>,
        cwd: Option<String>,
    },
    /// Hand off to an external GUI client (VNC viewer, RDP client).
    External(Vec<String>),
    /// Open the remote file browser rather than a shell.
    Browser,
}

impl SessionLaunch {
    /// A terminal launch with no working-directory override.
    pub(super) fn terminal(argv: Vec<String>) -> Self {
        Self::Terminal { argv, cwd: None }
    }
}

/// Phosphor glyph shown for a session kind in the type chooser. Every one of
/// these is listed in [`crate::terminal_fonts::UI_ICON_GLYPHS`], so the font
/// test proves they rasterize as icons rather than as Powerline separators.
pub const fn session_kind_icon(kind: SessionKind) -> &'static str {
    use egui_phosphor::regular as ph;
    match kind {
        SessionKind::Ssh => ph::TERMINAL_WINDOW,
        SessionKind::Sftp => ph::FOLDER_OPEN,
        SessionKind::Telnet => ph::TERMINAL,
        SessionKind::Rsh => ph::ARROW_SQUARE_OUT,
        SessionKind::RawSocket => ph::PLUGS_CONNECTED,
        SessionKind::Serial => ph::USB,
        SessionKind::Vnc => ph::MONITOR,
        SessionKind::Rdp => ph::DESKTOP_TOWER,
        SessionKind::Local => ph::COMMAND,
    }
}

/// The authentication choices offered in the session form: the word the form
/// stores (and [`SessionForm::to_profile`] parses) and what the menu shows.
/// Blank is automatic: a key file if one is given, otherwise the agent.
pub const AUTH_METHOD_CHOICES: &[(&str, &str)] = &[
    ("", "Automatic (key file if set, else agent)"),
    ("agent", "SSH agent"),
    ("identity", "Key file"),
    ("password", "Password (stored in the keyring)"),
];

/// The X11 forwarding choices, as [`AUTH_METHOD_CHOICES`].
pub const X11_CHOICES: &[(&str, &str)] = &[
    ("", "Off"),
    ("untrusted", "Untrusted (-X)"),
    ("trusted", "Trusted (-Y)"),
];

/// The menu text for the stored `value`. A value typed by hand before these
/// were menus, or loaded from an older form, shows as itself rather than being
/// silently changed to the first choice.
pub fn session_choice_label<'a>(value: &'a str, choices: &[(&'a str, &'a str)]) -> &'a str {
    let value = value.trim();
    choices
        .iter()
        .find(|(stored, _)| stored.eq_ignore_ascii_case(value))
        .map_or(value, |(_, label)| label)
}

/// Up and Down on a focused dropdown step its choice, as a closed GTK combo
/// box does; `at` is the current choice among `count`. Returns the new one.
///
/// egui's own dropdowns take no arrow keys: Down moved the focus to the
/// widget below, behind the open list, and Enter then opened that one, so
/// no dropdown could be changed without the mouse (found in the
/// keyboard-only pass of #150). The focus lock keeps the arrows here.
pub(super) fn combo_arrow_keys(
    combo: &eframe::egui::Response,
    at: Option<usize>,
    count: usize,
) -> Option<usize> {
    use eframe::egui::{EventFilter, Key, Modifiers};

    if !combo.has_focus() {
        return None;
    }
    combo.ctx.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            combo.id,
            EventFilter {
                tab: false,
                horizontal_arrows: false,
                vertical_arrows: true,
                escape: false,
            },
        )
    });
    let (down, up) = combo.ctx.input_mut(|input| {
        (
            input.consume_key(Modifiers::NONE, Key::ArrowDown),
            input.consume_key(Modifiers::NONE, Key::ArrowUp),
        )
    });
    if !(down || up) {
        return None;
    }
    let next = crate::controllers::dialog_focus::choice_step(at, down, count);
    if next.is_some() && next != at {
        combo.ctx.request_repaint();
    }
    next.filter(|next| Some(*next) != at)
}

/// A dropdown over `choices`, writing the chosen stored word into `value`.
pub(super) fn session_choice(
    ui: &mut eframe::egui::Ui,
    id: &str,
    value: &mut String,
    choices: &[(&str, &str)],
) {
    let shown = session_choice_label(value, choices).to_string();
    let combo = with_caret(
        ui.ctx(),
        eframe::egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .width(280.0),
    )
    .show_ui(ui, |ui| {
        for (stored, label) in choices {
            if ui
                .selectable_label(value.trim().eq_ignore_ascii_case(stored), *label)
                .clicked()
            {
                *value = (*stored).to_string();
            }
        }
    });
    let at = choices
        .iter()
        .position(|(stored, _)| stored.eq_ignore_ascii_case(value.trim()));
    if let Some(i) = combo_arrow_keys(&combo.response, at, choices.len()) {
        *value = choices[i].0.to_string();
    }
}

/// Label for a wizard input. Kept beside [`SessionKind::fields`] so adding a
/// field to a kind's table is enough to make the wizard render it.
pub const fn session_field_label(field: SessionField) -> &'static str {
    match field {
        SessionField::Host => "Host",
        SessionField::Port => "Port",
        SessionField::Username => "Username",
        SessionField::AuthMethod => "Authentication",
        SessionField::IdentityFile => "Identity file",
        SessionField::CredentialRef => "Credential reference",
        SessionField::RemoteDirectory => "Remote start directory",
        SessionField::JumpHost => "Jump host",
        SessionField::Keepalive => "Keepalive seconds",
        SessionField::X11 => "X11 forwarding",
        SessionField::AgentForwarding => "Agent forwarding",
        SessionField::Compression => "Compression",
        SessionField::PortForwards => "Port forwards",
        SessionField::Device => "Serial device",
        SessionField::Baud => "Baud rate",
        SessionField::Command => "Command",
        SessionField::KeepShellAfterCommand => "After the command",
        SessionField::WorkingDirectory => "Working directory",
        SessionField::TerminalProfile => "Terminal profile",
        SessionField::FileTransfer => "Remote files over",
    }
}

/// Labels of the inputs `form` still needs before it can be saved, in the
/// order the wizard lays them out. Empty means Save can proceed.
///
/// Only fields the kind actually requires are consulted, so the wizard never
/// blocks on a box it does not show - see [`SessionKind::required_fields`].
/// The name a session saves under: the one typed, or else its host, so a new
/// session is named after the server it connects to.
pub fn session_form_name(form: &SessionForm) -> &str {
    match form.name.trim() {
        "" if form.kind.shows(SessionField::Host) => form.host.trim(),
        name => name,
    }
}

pub fn session_form_blocking_fields(form: &SessionForm) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if session_form_name(form).is_empty() {
        missing.push("Name");
    }
    for field in form.kind.required_fields() {
        let blank = match field {
            SessionField::Host => form.host.trim().is_empty(),
            SessionField::Username => form.username.trim().is_empty(),
            SessionField::Device => form.device.trim().is_empty(),
            SessionField::Port => form.port.trim().is_empty(),
            // Nothing else is ever listed as required; a kind that required a
            // checkbox or a free-text option would be a contradiction.
            _ => false,
        };
        if blank {
            missing.push(session_field_label(*field));
        }
    }
    missing
}

/// Which step the new-session wizard is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionWizardStep {
    /// "Choose a session type\u{2026}" - the icon grid.
    ChooseKind,
    /// Fill in the inputs this kind uses.
    Configure(SessionKind),
}

/// Heading for the wizard's current step.
pub fn session_wizard_heading(step: SessionWizardStep, editing: Option<&str>) -> String {
    match (step, editing) {
        (SessionWizardStep::ChooseKind, _) => "Choose a session type\u{2026}".to_string(),
        (SessionWizardStep::Configure(kind), Some(name)) => {
            format!("Edit {} session '{name}'", kind.label())
        }
        (SessionWizardStep::Configure(kind), None) => format!("New {} session", kind.label()),
    }
}
