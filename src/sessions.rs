use crate::tunnels::PortForward;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum AuthMethod {
    Agent,
    IdentityFile,
    Password,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum X11ForwardingMode {
    Untrusted,
    Trusted,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CredentialRef(String);

impl CredentialRef {
    pub fn new(reference: impl Into<String>) -> Self {
        Self(reference.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What kind of connection a saved session opens. Everything in
/// `sessions.json` used to be implicitly SSH; this is the discriminant that
/// lets other protocols - and a plain local shell - be saved too.
///
/// Variant names are stable on disk. A profile written before this existed has
/// no `kind` key and deserializes as [`SessionKind::Ssh`], which is what it was.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    #[default]
    Ssh,
    Sftp,
    Telnet,
    /// `rsh`/`rlogin`: host plus an optional username, no port.
    Rsh,
    /// A bare TCP socket, for hand-driving a text protocol.
    RawSocket,
    /// A serial console: device path plus baud rate, no network endpoint.
    Serial,
    Vnc,
    Rdp,
    /// A shell on this machine, optionally through a terminal profile.
    Local,
}

impl SessionKind {
    /// Whether a session of this kind can also be reached over SFTP.
    ///
    /// Only the two that speak SSH. Telnet, rsh and a raw socket have no file
    /// transfer channel; a serial console and a local shell have no *remote*
    /// filesystem to browse; VNC and RDP hand off to another client entirely.
    /// Matched exhaustively, so a new kind has to state its own answer rather
    /// than inherit one from a fallback arm.
    pub const fn supports_sftp(self) -> bool {
        match self {
            Self::Ssh | Self::Sftp => true,
            Self::Telnet
            | Self::Rsh
            | Self::RawSocket
            | Self::Serial
            | Self::Vnc
            | Self::Rdp
            | Self::Local => false,
        }
    }
}

/// One input a session wizard can present. Which of these a kind actually uses
/// is a pure table ([`SessionKind::fields`]), so "only show fields valid for
/// this connection type" is decided by data rather than by UI conditionals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionField {
    Host,
    Port,
    Username,
    AuthMethod,
    IdentityFile,
    CredentialRef,
    RemoteDirectory,
    JumpHost,
    Keepalive,
    X11,
    AgentForwarding,
    Compression,
    PortForwards,
    /// Serial device path (`/dev/ttyUSB0`).
    Device,
    /// Serial baud rate.
    Baud,
    /// Local shell command line, or for SSH the remote command run on connect.
    Command,
    /// SSH: give a login shell once the remote command ends.
    KeepShellAfterCommand,
    /// Local working directory.
    WorkingDirectory,
    /// Terminal profile to launch through.
    TerminalProfile,
    /// SSH and SFTP: how the Remote files pane reaches the files (SFTP, or
    /// FTPS/FTP with an endpoint and login of their own).
    FileTransfer,
}

impl SessionKind {
    /// Every kind, in the order the session-type chooser lays them out.
    pub const ALL: [SessionKind; 9] = [
        SessionKind::Ssh,
        SessionKind::Sftp,
        SessionKind::Telnet,
        SessionKind::Rsh,
        SessionKind::RawSocket,
        SessionKind::Serial,
        SessionKind::Vnc,
        SessionKind::Rdp,
        SessionKind::Local,
    ];

    /// Label shown in the chooser and in session lists.
    pub const fn label(self) -> &'static str {
        match self {
            SessionKind::Ssh => "SSH",
            SessionKind::Sftp => "SFTP",
            SessionKind::Telnet => "Telnet",
            SessionKind::Rsh => "Rsh",
            SessionKind::RawSocket => "Raw socket",
            SessionKind::Serial => "Serial",
            SessionKind::Vnc => "VNC",
            SessionKind::Rdp => "RDP",
            SessionKind::Local => "Local shell",
        }
    }

    /// One-line description shown under the chooser once a kind is picked.
    pub const fn description(self) -> &'static str {
        match self {
            SessionKind::Ssh => {
                "Encrypted shell over SSH, with optional tunnels and X11 forwarding."
            }
            SessionKind::Sftp => "Browse and transfer files over SSH.",
            SessionKind::Telnet => "Unencrypted remote terminal. Credentials travel in the clear.",
            SessionKind::Rsh => "Legacy remote shell. Unencrypted and trust-based.",
            SessionKind::RawSocket => "Open a bare TCP connection and drive the protocol by hand.",
            SessionKind::Serial => "Attach to a serial console device.",
            SessionKind::Vnc => "Remote desktop over VNC, using an installed viewer.",
            SessionKind::Rdp => "Remote desktop over RDP, using an installed client.",
            SessionKind::Local => "A shell on this machine, saved with its own settings.",
        }
    }

    /// The default port for kinds that have one. `None` means the kind either
    /// takes no port or has no sensible default to prefill.
    pub const fn default_port(self) -> Option<u16> {
        match self {
            SessionKind::Ssh | SessionKind::Sftp => Some(22),
            SessionKind::Telnet => Some(23),
            SessionKind::Rdp => Some(3389),
            SessionKind::Vnc => Some(5900),
            SessionKind::Rsh
            | SessionKind::RawSocket
            | SessionKind::Serial
            | SessionKind::Local => None,
        }
    }

    /// The inputs this kind uses, in the order a wizard should present them.
    /// Read off what each protocol's argv builder actually consumes, so the
    /// wizard cannot offer a field the launcher would ignore.
    pub const fn fields(self) -> &'static [SessionField] {
        match self {
            SessionKind::Ssh => &[
                SessionField::Host,
                SessionField::Port,
                SessionField::Username,
                SessionField::AuthMethod,
                SessionField::IdentityFile,
                SessionField::CredentialRef,
                // An SSH session is also browsable over SFTP, so its remote
                // start directory is meaningful here too - not just for a
                // session saved as SFTP.
                SessionField::RemoteDirectory,
                SessionField::FileTransfer,
                SessionField::JumpHost,
                SessionField::Keepalive,
                SessionField::X11,
                SessionField::AgentForwarding,
                SessionField::Compression,
                SessionField::PortForwards,
                SessionField::Command,
                SessionField::KeepShellAfterCommand,
                SessionField::TerminalProfile,
            ],
            // SFTP shares the SSH transport but has no interactive shell, so
            // no X11, agent forwarding, or port forwards.
            SessionKind::Sftp => &[
                SessionField::Host,
                SessionField::Port,
                SessionField::Username,
                SessionField::AuthMethod,
                SessionField::IdentityFile,
                SessionField::CredentialRef,
                SessionField::RemoteDirectory,
                SessionField::FileTransfer,
                SessionField::JumpHost,
                SessionField::Keepalive,
                SessionField::Compression,
            ],
            // Telnet takes no username: the remote end prompts for login.
            SessionKind::Telnet => &[
                SessionField::Host,
                SessionField::Port,
                SessionField::TerminalProfile,
            ],
            // rlogin passes a username but has no port option.
            SessionKind::Rsh => &[
                SessionField::Host,
                SessionField::Username,
                SessionField::TerminalProfile,
            ],
            SessionKind::RawSocket => &[
                SessionField::Host,
                SessionField::Port,
                SessionField::TerminalProfile,
            ],
            SessionKind::Serial => &[
                SessionField::Device,
                SessionField::Baud,
                SessionField::TerminalProfile,
            ],
            // VNC and RDP hand off to an external GUI client, so none of the
            // terminal-side settings apply.
            SessionKind::Vnc => &[SessionField::Host, SessionField::Port],
            SessionKind::Rdp => &[
                SessionField::Host,
                SessionField::Port,
                SessionField::Username,
            ],
            SessionKind::Local => &[
                SessionField::Command,
                SessionField::WorkingDirectory,
                SessionField::TerminalProfile,
            ],
        }
    }

    /// Whether this kind uses `field`.
    pub fn shows(self, field: SessionField) -> bool {
        self.fields().contains(&field)
    }

    /// The inputs this kind cannot connect without. Deliberately separate from
    /// [`SessionKind::fields`]: that table decides what the wizard *shows*,
    /// this one decides what it *insists on*. A username or port the client
    /// can supply or prompt for stays optional, and a local shell needs nothing
    /// but a name.
    pub const fn required_fields(self) -> &'static [SessionField] {
        match self {
            // The username is optional, as in OpenSSH itself:
            // left blank, ssh takes it from `~/.ssh/config` or the local login.
            SessionKind::Ssh
            | SessionKind::Sftp
            | SessionKind::Rsh
            | SessionKind::Telnet
            | SessionKind::Vnc
            | SessionKind::Rdp => &[SessionField::Host],
            // A bare socket has no conventional port to prefill, so unlike the
            // others the user has to supply one.
            SessionKind::RawSocket => &[SessionField::Host, SessionField::Port],
            SessionKind::Serial => &[SessionField::Device],
            SessionKind::Local => &[],
        }
    }

    /// Whether `field` must be filled in for this kind.
    pub fn requires(self, field: SessionField) -> bool {
        self.required_fields().contains(&field)
    }

    /// Whether the kind authenticates over the SSH transport, and so has
    /// meaningful auth-method, identity-file, and credential settings.
    pub const fn uses_ssh_auth(self) -> bool {
        matches!(self, SessionKind::Ssh | SessionKind::Sftp)
    }

    /// Whether the kind reaches a network host at all. Serial and local
    /// sessions do not, which is why they must not be host-validated.
    pub const fn is_networked(self) -> bool {
        !matches!(self, SessionKind::Serial | SessionKind::Local)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionProfile {
    pub name: String,
    /// What this session connects to. Absent from profiles written before
    /// typed sessions existed, which were all SSH.
    #[serde(default)]
    pub kind: SessionKind,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub folder: Option<String>,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub auth_method: AuthMethod,
    pub identity_file: Option<String>,
    pub credential_ref: Option<CredentialRef>,
    #[serde(default)]
    pub remote_directory: Option<String>,
    pub terminal_profile: Option<String>,
    pub keepalive_seconds: Option<u16>,
    pub port_forwards: Vec<PortForward>,
    pub jump_host: Option<Box<SessionProfile>>,
    pub x11_forwarding: Option<X11ForwardingMode>,
    /// Forward the local SSH agent to the remote host (`ssh -A`). Off by
    /// default: a root user on the remote host can use the forwarded
    /// agent to authenticate as you while the session is open.
    pub agent_forwarding: bool,
    /// Compress the SSH transport (`ssh -C`), useful on slow links.
    pub compression: bool,
    /// Optional sRGB accent color for this session, applied to both its
    /// sidebar entry and its terminal tab. `None` inherits the group color.
    pub color: Option<[u8; 3]>,
    /// [`SessionKind::Local`]: the command line to run instead of the user's
    /// login shell. `None` runs the shell `local_shell_argv` would pick.
    #[serde(default)]
    pub command: Option<String>,
    /// [`SessionKind::Ssh`]: once `command` ends, run a login shell instead of
    /// closing ("do not exit after the command ends").
    #[serde(default)]
    pub keep_shell_after_command: bool,
    /// [`SessionKind::Ssh`]: bring `port_forwards` up as a standalone tunnel
    /// when OpenXterm starts — MobaSSHTunnel's "Autostart".
    #[serde(default)]
    pub start_tunnel_at_launch: bool,
    /// [`SessionKind::Local`]: directory to start the shell in. `None` starts
    /// wherever OpenXterm itself was launched from.
    #[serde(default)]
    pub working_directory: Option<String>,
    /// [`SessionKind::Serial`]: the console device, e.g. `/dev/ttyUSB0`.
    #[serde(default)]
    pub device: Option<String>,
    /// [`SessionKind::Serial`]: line speed. `None` leaves the tool's default.
    #[serde(default)]
    pub baud: Option<u32>,
    /// [`SessionKind::Ssh`] and [`SessionKind::Sftp`]: how the Remote files
    /// pane reaches this session's files. Absent from profiles written before
    /// FTP existed, which all meant SFTP over the session's own SSH login.
    #[serde(default)]
    pub file_transfer: FileTransfer,
}

/// The protocol the Remote files pane uses for a session.
///
/// Saved in snake_case like [`SessionKind`]; the capitalised spelling the
/// first FTP builds wrote is still read.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferProtocol {
    /// SFTP over the session's SSH login: OpenSSH's host-key checks and the
    /// session's own identity. The default, and the only choice that is not
    /// asked for by name.
    #[default]
    #[serde(alias = "Sftp")]
    Sftp,
    /// FTP over TLS, with the server's certificate and name verified.
    #[serde(alias = "Ftps")]
    Ftps,
    /// Plain FTP: the password and every file cross the network readable.
    /// Only ever used when chosen, and the pane says so while it is in use.
    #[serde(alias = "Ftp")]
    Ftp,
}

impl TransferProtocol {
    pub const ALL: [TransferProtocol; 3] = [Self::Sftp, Self::Ftps, Self::Ftp];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sftp => "SFTP (over this session's SSH login)",
            Self::Ftps => "FTPS (FTP over TLS)",
            Self::Ftp => "FTP (unencrypted)",
        }
    }

    /// The short name the Remote files pane shows beside the endpoint.
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Sftp => "SFTP",
            Self::Ftps => "FTPS",
            Self::Ftp => "FTP",
        }
    }
}

/// How a session's files are reached, when that is not SFTP over its SSH
/// login. Every field is optional; what is left out comes from the session
/// (see [`crate::controllers::remote_transfer::endpoint`]).
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct FileTransfer {
    #[serde(default)]
    pub protocol: TransferProtocol,
    /// Another host for the files; `None` is the session's own.
    #[serde(default)]
    pub host: Option<String>,
    /// `None` is the protocol's own port: 21, or 990 for implicit FTPS.
    #[serde(default)]
    pub port: Option<u16>,
    /// The FTP login name; `None` is the session's username.
    #[serde(default)]
    pub username: Option<String>,
    /// Where the FTP password is kept in the desktop keyring. The password
    /// itself is never in this file. FTP never uses the SSH session's
    /// credential: a transfer identity is only what was saved here.
    #[serde(default)]
    pub credential_ref: Option<CredentialRef>,
    /// FTPS: TLS from the first byte (port 990) instead of `AUTH TLS` on a
    /// plain connection.
    #[serde(default)]
    pub implicit_tls: bool,
    /// FTPS: the SHA-256 of one certificate the user chose to trust for this
    /// session's endpoint after it failed verification (self-signed, or a
    /// name that does not match). Only that exact certificate is accepted;
    /// any other one is verified normally. Lowercase hex.
    #[serde(default)]
    pub trusted_certificate: Option<String>,
}

impl Default for SessionProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: SessionKind::Ssh,
            host: String::new(),
            port: 22,
            username: String::new(),
            auth_method: AuthMethod::Agent,
            identity_file: None,
            credential_ref: None,
            folder: None,
            tags: Vec::new(),
            favorite: false,
            terminal_profile: None,
            keepalive_seconds: None,
            port_forwards: Vec::new(),
            jump_host: None,
            x11_forwarding: None,
            agent_forwarding: false,
            compression: false,
            remote_directory: None,
            color: None,
            command: None,
            keep_shell_after_command: false,
            start_tunnel_at_launch: false,
            working_directory: None,
            device: None,
            baud: None,
            file_transfer: FileTransfer::default(),
        }
    }
}

impl SessionProfile {
    pub fn ssh(
        name: impl Into<String>,
        host: impl Into<String>,
        username: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            host: host.into(),
            username: username.into(),
            ..Self::default()
        }
    }

    /// A saved local shell. Needs no endpoint at all: with no `command` it
    /// runs the same shell the toolbar's Local terminal action would.
    pub fn local(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SessionKind::Local,
            ..Self::default()
        }
    }

    /// A saved serial console on `device`, e.g. `/dev/ttyUSB0`.
    pub fn serial(name: impl Into<String>, device: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: SessionKind::Serial,
            device: Some(device.into()),
            ..Self::default()
        }
    }

    /// Set the connection kind, keeping every other field as-is.
    pub fn with_kind(mut self, kind: SessionKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    pub fn with_folder(mut self, folder: impl Into<String>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        let tag = tag.into();
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
        self
    }

    pub fn favorite(mut self) -> Self {
        self.favorite = true;
        self
    }

    pub fn with_identity_file(mut self, path: impl Into<String>) -> Self {
        self.auth_method = AuthMethod::IdentityFile;
        self.identity_file = Some(path.into());
        self
    }

    pub fn with_password_auth(mut self) -> Self {
        self.auth_method = AuthMethod::Password;
        self
    }

    pub fn with_credential_ref(mut self, credential_ref: CredentialRef) -> Self {
        self.credential_ref = Some(credential_ref);
        self
    }

    pub fn with_terminal_profile(mut self, terminal_profile: impl Into<String>) -> Self {
        self.terminal_profile = Some(terminal_profile.into());
        self
    }

    pub fn with_keepalive_seconds(mut self, seconds: u16) -> Self {
        self.keepalive_seconds = Some(seconds);
        self
    }

    pub fn with_port_forward(mut self, port_forward: PortForward) -> Self {
        self.port_forwards.push(port_forward);
        self
    }

    pub fn with_jump_host(mut self, jump_host: SessionProfile) -> Self {
        self.jump_host = Some(Box::new(jump_host));
        self
    }

    /// The OpenSSH destination: `user@host`, or just `host` when no username
    /// is set, so ssh takes the user from `~/.ssh/config` or the local login.
    pub fn destination(&self) -> String {
        match self.username.trim() {
            "" => self.host.clone(),
            user => format!("{user}@{}", self.host),
        }
    }

    /// Render this profile as an OpenSSH `ProxyJump` destination.
    pub fn proxy_jump_spec(&self) -> String {
        let host = if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let mut destination = match self.username.trim() {
            "" => host,
            user => format!("{user}@{host}"),
        };
        if self.port != 22 {
            destination.push(':');
            destination.push_str(&self.port.to_string());
        }
        destination
    }

    pub fn with_x11_forwarding(mut self, mode: X11ForwardingMode) -> Self {
        self.x11_forwarding = Some(mode);
        self
    }

    /// Whether this profile's kind insists on `field` being filled in.
    pub fn requires_field(&self, field: SessionField) -> bool {
        self.kind.requires(field)
    }

    /// Clear every setting this profile's kind does not use.
    ///
    /// The wizard only *shows* a kind's own fields, but a session retyped from
    /// SSH to Serial would otherwise keep its old host, jump host and port
    /// forwards on disk - invisible in the UI yet still serialized, and
    /// misleading to anyone reading `sessions.json`. Normalizing on save makes
    /// "only the fields this connection type uses" a property of the data
    /// rather than of the form that happened to write it.
    pub fn normalize_for_kind(&mut self) {
        let kind = self.kind;
        let hides = |field: SessionField| !kind.shows(field);

        if hides(SessionField::Host) {
            self.host.clear();
        }
        if hides(SessionField::Username) {
            self.username.clear();
        }
        if !kind.uses_ssh_auth() {
            self.auth_method = AuthMethod::Agent;
            self.identity_file = None;
            self.credential_ref = None;
        }
        if hides(SessionField::RemoteDirectory) {
            self.remote_directory = None;
        }
        if hides(SessionField::JumpHost) {
            self.jump_host = None;
        }
        if hides(SessionField::Keepalive) {
            self.keepalive_seconds = None;
        }
        if hides(SessionField::X11) {
            self.x11_forwarding = None;
        }
        if hides(SessionField::AgentForwarding) {
            self.agent_forwarding = false;
        }
        if hides(SessionField::Compression) {
            self.compression = false;
        }
        if hides(SessionField::PortForwards) {
            self.port_forwards.clear();
        }
        if self.port_forwards.is_empty() {
            self.start_tunnel_at_launch = false;
        }
        if hides(SessionField::TerminalProfile) {
            self.terminal_profile = None;
        }
        if hides(SessionField::Command) {
            self.command = None;
        }
        if hides(SessionField::KeepShellAfterCommand) {
            self.keep_shell_after_command = false;
        }
        if hides(SessionField::WorkingDirectory) {
            self.working_directory = None;
        }
        if hides(SessionField::Device) {
            self.device = None;
        }
        if hides(SessionField::Baud) {
            self.baud = None;
        }
    }

    pub fn validate(&self) -> Result<(), Vec<SessionValidationError>> {
        let mut errors = Vec::new();

        // Every check below is gated on the kind, so a serial console is not
        // asked for a hostname and a local shell is not asked for a login.
        // Which fields a kind insists on lives in `required_fields`.
        if self.name.trim().is_empty() {
            errors.push(SessionValidationError::MissingName);
        }
        if self.requires_field(SessionField::Host) && self.host.trim().is_empty() {
            errors.push(SessionValidationError::MissingHost);
        }
        if self.requires_field(SessionField::Username) && self.username.trim().is_empty() {
            errors.push(SessionValidationError::MissingUsername);
        }
        // Both end up as command-line arguments. A leading dash would be read
        // as an option, and `-oProxyCommand=...` runs a command.
        if self.kind.is_networked() && !is_safe_argument(&self.host, false) {
            errors.push(SessionValidationError::InvalidHost);
        }
        if !is_safe_argument(&self.username, true) {
            errors.push(SessionValidationError::InvalidUsername);
        }
        if self.requires_field(SessionField::Device)
            && self
                .device
                .as_deref()
                .is_none_or(|device| device.trim().is_empty())
        {
            errors.push(SessionValidationError::MissingDevice);
        }
        // Port 0 is only wrong for kinds that dial one. Serial and local
        // sessions keep the struct's default 22 and simply never read it.
        if self.kind.shows(SessionField::Port) && self.port == 0 {
            errors.push(SessionValidationError::InvalidPort);
        }
        if self.kind.shows(SessionField::Keepalive) && self.keepalive_seconds == Some(0) {
            errors.push(SessionValidationError::InvalidKeepalive);
        }
        if self.kind.uses_ssh_auth()
            && self.auth_method == AuthMethod::Password
            && self.credential_ref.is_none()
        {
            errors.push(SessionValidationError::MissingCredentialReference);
        }
        if self.kind.shows(SessionField::PortForwards)
            && self
                .port_forwards
                .iter()
                .any(|port_forward| port_forward.validate().is_err())
        {
            errors.push(SessionValidationError::InvalidPortForward);
        }
        if self.kind.shows(SessionField::JumpHost) {
            if let Some(jump_host) = &self.jump_host {
                if jump_host.validate().is_err() {
                    errors.push(SessionValidationError::InvalidJumpHost);
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// Whether `value` can go on a command line as a host or username: no
/// leading dash, no control characters, and (for a host) no whitespace.
/// Empty passes; whether a field may be empty is checked separately.
fn is_safe_argument(value: &str, allow_spaces: bool) -> bool {
    !value.starts_with('-')
        && !value
            .chars()
            .any(|ch| ch.is_control() || (!allow_spaces && ch.is_whitespace()))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionValidationError {
    MissingName,
    MissingHost,
    MissingUsername,
    /// A host that starts with `-`, or holds whitespace or control characters.
    InvalidHost,
    /// A username that starts with `-` or holds control characters.
    InvalidUsername,
    InvalidPort,
    InvalidKeepalive,
    MissingCredentialReference,
    InvalidPortForward,
    InvalidJumpHost,
    /// A serial session was saved without a console device.
    MissingDevice,
}
