//! Which protocol, endpoint and identity the Remote files pane uses for a
//! session, and what it shows about them.
//!
//! SFTP over the session's own SSH login is the default and needs nothing
//! configured. FTPS and FTP are used only when chosen in the session's
//! settings, with an endpoint and login of their own where those were saved,
//! falling back to the session's host and username, never to its SSH
//! credential. The pane shows the result on every frame, so which identity
//! the files are reached as is never a guess.

use crate::sessions::{CredentialRef, FileTransfer, SessionKind, SessionProfile, TransferProtocol};

/// The FTP control port for explicit TLS (`AUTH TLS`) and for plain FTP.
pub const FTP_PORT: u16 = 21;
/// The port implicit FTPS listens on.
pub const FTPS_IMPLICIT_PORT: u16 = 990;

/// Where and as whom a session's files are reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferEndpoint {
    pub protocol: TransferProtocol,
    pub host: String,
    pub port: u16,
    pub username: String,
    /// The secret's keyring reference: the session's own for SFTP (OpenSSH
    /// uses it through askpass), the transfer setting's for FTP.
    pub credential: Option<CredentialRef>,
}

/// The endpoint `profile` reaches its files through. `None` for a session
/// kind with no remote files (Telnet, a serial console, a local shell).
pub fn endpoint(profile: &SessionProfile) -> Option<TransferEndpoint> {
    if !matches!(profile.kind, SessionKind::Ssh | SessionKind::Sftp) {
        return None;
    }
    let transfer = &profile.file_transfer;
    match transfer.protocol {
        TransferProtocol::Sftp => Some(TransferEndpoint {
            protocol: TransferProtocol::Sftp,
            host: profile.host.clone(),
            port: profile.port,
            username: profile.username.clone(),
            credential: profile.credential_ref.clone(),
        }),
        protocol @ (TransferProtocol::Ftps | TransferProtocol::Ftp) => {
            let default_port = if protocol == TransferProtocol::Ftps && transfer.implicit_tls {
                FTPS_IMPLICIT_PORT
            } else {
                FTP_PORT
            };
            Some(TransferEndpoint {
                protocol,
                host: non_blank(transfer.host.as_deref())
                    .unwrap_or(&profile.host)
                    .to_string(),
                // Never the session's own port: that is SSH's.
                port: transfer.port.unwrap_or(default_port),
                username: non_blank(transfer.username.as_deref())
                    .unwrap_or(&profile.username)
                    .to_string(),
                // The transfer setting's own, or none: an FTP login never
                // borrows the SSH session's secret.
                credential: transfer.credential_ref.clone(),
            })
        }
    }
}

fn non_blank(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// The line the Remote files pane shows under its heading: protocol, login
/// and endpoint, e.g. `FTPS · alice@files.example.com:21`.
pub fn identity_line(endpoint: &TransferEndpoint) -> String {
    let user = if endpoint.username.is_empty() {
        String::new()
    } else {
        format!("{}@", endpoint.username)
    };
    format!(
        "{} \u{00b7} {user}{}:{}",
        endpoint.protocol.short_name(),
        endpoint.host,
        endpoint.port
    )
}

/// The warning plain FTP carries for as long as it is in use. `None` for the
/// encrypted protocols.
pub fn insecurity_warning(protocol: TransferProtocol) -> Option<&'static str> {
    (protocol == TransferProtocol::Ftp).then_some(
        "Plain FTP: your password and every file cross the network unencrypted. \
         Use SFTP or FTPS where the server offers them.",
    )
}

/// What the session editor's Remote files inputs hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransferForm {
    pub protocol: TransferProtocol,
    pub host: String,
    pub port: String,
    pub username: String,
    pub implicit_tls: bool,
}

impl TransferForm {
    pub fn from_settings(settings: &FileTransfer) -> Self {
        Self {
            protocol: settings.protocol,
            host: settings.host.clone().unwrap_or_default(),
            port: settings
                .port
                .map(|port| port.to_string())
                .unwrap_or_default(),
            username: settings.username.clone().unwrap_or_default(),
            implicit_tls: settings.implicit_tls,
        }
    }
}

/// The settings a save of `form` leaves, from `before` (what the session had)
/// and `session_name` (for a new keyring reference).
///
/// - SFTP keeps nothing: the overrides only mean something for FTP.
/// - FTP and FTPS keep the session's keyring reference for the transfer
///   password, or make one, `keyring://openxterm/<session>/ftp`, distinct
///   from the SSH one so the two never stand in for each other.
/// - A trusted certificate is kept only while the endpoint (host, port, TLS
///   mode) is unchanged: trust was given to that server, not to whatever the
///   session is pointed at next.
pub fn settings_from_form(
    form: &TransferForm,
    before: &FileTransfer,
    session_name: &str,
) -> Result<FileTransfer, String> {
    if form.protocol == TransferProtocol::Sftp {
        return Ok(FileTransfer::default());
    }
    let text = |value: &str| {
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_string())
    };
    let port = match form.port.trim() {
        "" => None,
        port => Some(
            port.parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or_else(|| format!("invalid file transfer port '{port}'"))?,
        ),
    };
    let host = text(&form.host);
    if host
        .as_deref()
        .is_some_and(|host| host.contains(char::is_whitespace))
    {
        return Err("the file transfer host cannot contain spaces".to_string());
    }
    let implicit_tls = form.protocol == TransferProtocol::Ftps && form.implicit_tls;
    let same_endpoint = before.protocol == form.protocol
        && before.host == host
        && before.port == port
        && before.implicit_tls == implicit_tls;
    let credential_ref = before
        .credential_ref
        .clone()
        .unwrap_or_else(|| transfer_keyring_reference(session_name));
    Ok(FileTransfer {
        protocol: form.protocol,
        host,
        port,
        username: text(&form.username),
        credential_ref: Some(credential_ref),
        implicit_tls,
        trusted_certificate: if same_endpoint && form.protocol == TransferProtocol::Ftps {
            before.trusted_certificate.clone()
        } else {
            None
        },
    })
}

/// The keyring reference a session's FTP password is kept under.
pub fn transfer_keyring_reference(session_name: &str) -> CredentialRef {
    let slug: String = session_name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    CredentialRef::new(format!("keyring://openxterm/{slug}/ftp"))
}

/// What to do with an FTPS certificate that failed verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertificateDecision {
    /// The one certificate the user chose to trust for this endpoint.
    AcceptPinned,
    /// Refuse, and say why with the certificate's fingerprint, so the user
    /// can decide whether to trust exactly this one.
    Refuse,
}

/// Decide on a certificate whose normal verification failed: accepted only
/// when its SHA-256 (`fingerprint`, lowercase hex) is the session's pinned
/// one. A certificate that verifies normally never reaches this question.
pub fn certificate_decision(pinned: Option<&str>, fingerprint: &str) -> CertificateDecision {
    match pinned {
        Some(pinned) if pinned.eq_ignore_ascii_case(fingerprint) && fingerprint.len() == 64 => {
            CertificateDecision::AcceptPinned
        }
        _ => CertificateDecision::Refuse,
    }
}

/// Why an FTPS certificate was refused, as the pane says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertificateFault {
    /// Not signed by an authority this machine trusts (self-signed, or a
    /// private CA).
    UnknownIssuer,
    /// Valid, but for another name than the one connected to.
    WrongName,
    Expired,
    NotYetValid,
    Revoked,
    Other,
}

impl CertificateFault {
    pub const fn explanation(self) -> &'static str {
        match self {
            Self::UnknownIssuer => {
                "it is not signed by an authority this computer trusts (self-signed, or a \
                 private certificate authority)"
            }
            Self::WrongName => "it was issued for a different server name",
            Self::Expired => "it has expired",
            Self::NotYetValid => "it is not valid yet (check this computer's clock)",
            Self::Revoked => "it has been revoked",
            Self::Other => "it could not be verified",
        }
    }

    /// Whether trusting this exact certificate is offered. Not for a revoked
    /// one: its owner said not to.
    pub const fn can_be_trusted(self) -> bool {
        !matches!(self, Self::Revoked)
    }
}

/// The sentence the pane shows for a refused certificate.
pub fn certificate_message(host: &str, fault: CertificateFault, fingerprint: &str) -> String {
    format!(
        "The FTPS certificate of {host} was refused: {}. Its SHA-256 fingerprint is {}. \
         Nothing was sent to the server.",
        fault.explanation(),
        grouped_fingerprint(fingerprint)
    )
}

/// `ab12cd...` as `AB:12:CD:...`, the way certificate viewers show it, so it
/// can be compared with what the server's administrator reads out.
pub fn grouped_fingerprint(hex: &str) -> String {
    hex.as_bytes()
        .chunks(2)
        .map(|pair| String::from_utf8_lossy(pair).to_ascii_uppercase())
        .collect::<Vec<_>>()
        .join(":")
}

/// Most entries a listing keeps. A server that sends more is cut off with a
/// note rather than allowed to fill memory.
pub const MAX_LISTING_ENTRIES: usize = 100_000;

/// Whether a name from a server's listing can be shown and acted on: not
/// `.` or `..`, not empty, and no `/`, NUL or line break, any of which would
/// let a hostile server's listing point an action somewhere else than the
/// row the user picked (`../../.bashrc` as a "file name").
pub fn listing_name_is_safe(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0', '\n', '\r'])
}
