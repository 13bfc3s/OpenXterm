//! FTP and FTPS for the Remote files pane (#162).
//!
//! In process, through suppaftp on rustls, rather than through an external
//! client: the password goes from the keyring to the server's `PASS` and
//! nowhere else, never into an argv, an environment or a process listing.
//!
//! FTPS verifies the server's certificate against this machine's CA store
//! and its name against the host connected to. The one exception is a
//! certificate the user chose to trust for this session's endpoint, matched
//! by its SHA-256 ([`crate::controllers::remote_transfer::certificate_decision`]);
//! a refusal carries that fingerprint and the reason, so the choice can be
//! offered. Plain FTP is used only when the session asks for it by name.
//!
//! Every connection has timeouts, every transfer can be cancelled, and a
//! download is written beside its destination and renamed into place only
//! when complete, so a cancelled or failed one leaves nothing half-written.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use sha2::{Digest, Sha256};
use suppaftp::list::ListParser;
use suppaftp::types::FileType;
use suppaftp::{RustlsConnector, RustlsFtpStream};

use crate::controllers::remote_transfer::{
    certificate_decision, listing_name_is_safe, CertificateDecision, CertificateFault,
    TransferEndpoint, MAX_LISTING_ENTRIES,
};
use crate::credentials::CredentialSecret;
use crate::sessions::{SessionProfile, TransferProtocol};
use crate::sftp::{RemoteEntry, RemoteEntryKind, RemotePath};

/// How long to wait for the server to accept a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a read or write may stall before the connection counts as lost.
const IO_TIMEOUT: Duration = Duration::from_secs(30);
/// Transfer chunk: the granularity of cancellation and progress.
const CHUNK: usize = 64 * 1024;

/// Everything needed to open an FTP or FTPS connection for a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FtpPlan {
    pub endpoint: TransferEndpoint,
    pub implicit_tls: bool,
    /// The certificate the user chose to trust, lowercase hex SHA-256.
    pub trusted_certificate: Option<String>,
}

impl FtpPlan {
    /// The plan for `profile`, or `None` when it does not use FTP or FTPS.
    pub fn for_profile(profile: &SessionProfile) -> Option<Self> {
        let endpoint = crate::controllers::remote_transfer::endpoint(profile)?;
        if endpoint.protocol == TransferProtocol::Sftp {
            return None;
        }
        Some(Self {
            endpoint,
            implicit_tls: profile.file_transfer.implicit_tls,
            trusted_certificate: profile.file_transfer.trusted_certificate.clone(),
        })
    }

    fn tls(&self) -> bool {
        self.endpoint.protocol == TransferProtocol::Ftps
    }
}

/// A refused FTPS certificate: why, and the SHA-256 of the certificate the
/// server presented, so the user can be offered to trust exactly that one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateProblem {
    pub fault: CertificateFault,
    /// Lowercase hex SHA-256 of the end-entity certificate.
    pub fingerprint: String,
}

/// Why an FTP operation did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FtpFailure {
    /// FTPS certificate refused; nothing, not even the login, was sent.
    Certificate(CertificateProblem),
    /// The server refused the login.
    Login(String),
    /// Could not connect, or the connection was lost or timed out.
    Connection(String),
    /// The server refused or failed a command.
    Server(String),
    /// A local file could not be read or written.
    Local(String),
    /// The user cancelled.
    Cancelled,
}

impl std::fmt::Display for FtpFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Certificate(problem) => write!(
                formatter,
                "the server's certificate was refused: {}",
                problem.fault.explanation()
            ),
            Self::Login(reason) => write!(formatter, "login refused: {reason}"),
            Self::Connection(reason) => write!(formatter, "connection failed: {reason}"),
            Self::Server(reason) => write!(formatter, "the server refused: {reason}"),
            Self::Local(reason) => write!(formatter, "{reason}"),
            Self::Cancelled => formatter.write_str("cancelled"),
        }
    }
}

/// Lowercase hex SHA-256 of a DER certificate.
pub fn certificate_fingerprint(der: &[u8]) -> String {
    Sha256::digest(der)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The fault a rustls verification error stands for.
pub fn certificate_fault(error: &rustls::Error) -> CertificateFault {
    match error {
        rustls::Error::InvalidCertificate(error) => match error {
            CertificateError::UnknownIssuer | CertificateError::BadSignature => {
                CertificateFault::UnknownIssuer
            }
            CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => {
                CertificateFault::WrongName
            }
            CertificateError::Expired | CertificateError::ExpiredContext { .. } => {
                CertificateFault::Expired
            }
            CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => {
                CertificateFault::NotYetValid
            }
            CertificateError::Revoked => CertificateFault::Revoked,
            // A self-signed certificate made with `openssl req -x509` is
            // marked as a CA, and webpki reports a CA used as a server's own
            // certificate as an "other" error. To the user it is what it is:
            // self-signed.
            CertificateError::Other(other)
                if format!("{other:?}").contains("CaUsedAsEndEntity") =>
            {
                CertificateFault::UnknownIssuer
            }
            _ => CertificateFault::Other,
        },
        _ => CertificateFault::Other,
    }
}

/// The normal web-PKI checks against the system CA store, with the session's
/// one trusted certificate as the only exception. A refusal is recorded in
/// `refused`, because by the time it surfaces from suppaftp it is a string.
#[derive(Debug)]
struct SessionVerifier {
    webpki: Arc<WebPkiServerVerifier>,
    provider: Arc<CryptoProvider>,
    pinned: Option<String>,
    refused: Arc<Mutex<Option<CertificateProblem>>>,
}

impl ServerCertVerifier for SessionVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match self.webpki.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        ) {
            Ok(verified) => Ok(verified),
            Err(error) => {
                let fingerprint = certificate_fingerprint(end_entity);
                match certificate_decision(self.pinned.as_deref(), &fingerprint) {
                    CertificateDecision::AcceptPinned => Ok(ServerCertVerified::assertion()),
                    CertificateDecision::Refuse => {
                        if let Ok(mut slot) = self.refused.lock() {
                            *slot = Some(CertificateProblem {
                                fault: certificate_fault(&error),
                                fingerprint,
                            });
                        }
                        Err(error)
                    }
                }
            }
        }
    }

    // The handshake's own signatures are always checked, pinned or not: a
    // pin trusts a certificate, not whoever replays it.
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// The CA certificates this machine trusts. `OPENXTERM_FTP_CA_FILE` adds one
/// PEM file to them, for the live tests' throwaway CA; it never replaces the
/// system store and never disables a check.
fn root_store() -> Result<RootCertStore, FtpFailure> {
    let mut roots = RootCertStore::empty();
    for certificate in rustls_native_certs::load_native_certs().certs {
        let _ = roots.add(certificate);
    }
    if let Some(extra) = std::env::var_os("OPENXTERM_FTP_CA_FILE") {
        let pem = std::fs::read(&extra)
            .map_err(|error| FtpFailure::Local(format!("could not read the CA file: {error}")))?;
        for certificate in rustls::pki_types::pem::PemObject::pem_slice_iter(&pem) {
            let certificate: CertificateDer<'static> =
                certificate.map_err(|error| FtpFailure::Local(format!("bad CA file: {error}")))?;
            let _ = roots.add(certificate);
        }
    }
    if roots.is_empty() {
        return Err(FtpFailure::Connection(
            "no trusted certificate authorities were found on this computer (install \
             ca-certificates)"
                .to_string(),
        ));
    }
    Ok(roots)
}

fn tls_config(
    pinned: Option<String>,
    refused: Arc<Mutex<Option<CertificateProblem>>>,
) -> Result<Arc<ClientConfig>, FtpFailure> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let webpki =
        WebPkiServerVerifier::builder_with_provider(Arc::new(root_store()?), Arc::clone(&provider))
            .build()
            .map_err(|error| FtpFailure::Connection(format!("TLS setup failed: {error}")))?;
    let verifier = SessionVerifier {
        webpki,
        provider: Arc::clone(&provider),
        pinned,
        refused,
    };
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| FtpFailure::Connection(format!("TLS setup failed: {error}")))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// An open, logged-in FTP or FTPS connection.
pub struct FtpSession {
    stream: RustlsFtpStream,
}

impl std::fmt::Debug for FtpSession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("FtpSession")
    }
}

fn resolve(endpoint: &TransferEndpoint) -> Result<SocketAddr, FtpFailure> {
    (endpoint.host.as_str(), endpoint.port)
        .to_socket_addrs()
        .map_err(|error| FtpFailure::Connection(format!("{}: {error}", endpoint.host)))?
        .next()
        .ok_or_else(|| FtpFailure::Connection(format!("{} has no address", endpoint.host)))
}

fn tcp_connect(address: SocketAddr) -> Result<TcpStream, FtpFailure> {
    let stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT)
        .map_err(|error| FtpFailure::Connection(format!("{address}: {error}")))?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    Ok(stream)
}

/// Map a suppaftp error, preferring a recorded certificate refusal: that is
/// the one the user can act on, and by now it is only a string in `error`.
fn failure(
    error: suppaftp::FtpError,
    refused: &Arc<Mutex<Option<CertificateProblem>>>,
) -> FtpFailure {
    if let Some(problem) = refused.lock().ok().and_then(|mut slot| slot.take()) {
        return FtpFailure::Certificate(problem);
    }
    match error {
        suppaftp::FtpError::ConnectionError(error) => FtpFailure::Connection(error.to_string()),
        suppaftp::FtpError::SecureError(error) => FtpFailure::Connection(error),
        suppaftp::FtpError::UnexpectedResponse(response) => {
            FtpFailure::Server(String::from_utf8_lossy(&response.body).trim().to_string())
        }
        other => FtpFailure::Server(other.to_string()),
    }
}

/// Open and log in. FTPS secures the control connection before the login,
/// so the password only ever crosses it encrypted.
pub fn connect(plan: &FtpPlan, password: &CredentialSecret) -> Result<FtpSession, FtpFailure> {
    let refused = Arc::new(Mutex::new(None));
    let address = resolve(&plan.endpoint)?;
    let host = plan.endpoint.host.as_str();
    let mut stream = if plan.tls() {
        let config = tls_config(plan.trusted_certificate.clone(), Arc::clone(&refused))?;
        let connector = RustlsConnector::from(config);
        if plan.implicit_tls {
            // suppaftp's implicit connect takes an address, not a socket;
            // the timeouts are set on the control socket right after.
            let stream = RustlsFtpStream::connect_secure_implicit(address, connector, host)
                .map_err(|error| failure(error, &refused))?;
            let _ = stream.get_ref().set_read_timeout(Some(IO_TIMEOUT));
            let _ = stream.get_ref().set_write_timeout(Some(IO_TIMEOUT));
            stream
        } else {
            RustlsFtpStream::connect_with_stream(tcp_connect(address)?)
                .map_err(|error| failure(error, &refused))?
                .into_secure(connector, host)
                .map_err(|error| failure(error, &refused))?
        }
    } else {
        RustlsFtpStream::connect_with_stream(tcp_connect(address)?)
            .map_err(|error| failure(error, &refused))?
    };
    // Data connections get the same timeouts as the control one.
    stream = stream.passive_stream_builder(|address| {
        let stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT)
            .map_err(suppaftp::FtpError::ConnectionError)?;
        let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
        Ok(stream)
    });
    match stream.login(plan.endpoint.username.as_str(), password.expose()) {
        Ok(()) => {}
        Err(suppaftp::FtpError::UnexpectedResponse(response)) => {
            return Err(FtpFailure::Login(
                String::from_utf8_lossy(&response.body).trim().to_string(),
            ))
        }
        Err(error) => return Err(failure(error, &refused)),
    }
    stream
        .transfer_type(FileType::Binary)
        .map_err(|error| failure(error, &refused))?;
    Ok(FtpSession { stream })
}

fn server(error: suppaftp::FtpError) -> FtpFailure {
    failure(error, &Arc::new(Mutex::new(None)))
}

impl FtpSession {
    /// The login directory.
    pub fn home(&mut self) -> Result<RemotePath, FtpFailure> {
        let path = self.stream.pwd().map_err(server)?;
        RemotePath::new(&path)
            .map_err(|_| FtpFailure::Server(format!("unusable home directory '{path}'")))
    }

    /// The entries of `directory`, through MLSD where the server has it and
    /// a Unix-style LIST where it does not. Names a hostile server could use
    /// to point an action elsewhere are dropped; see
    /// [`listing_name_is_safe`].
    pub fn list(&mut self, directory: &RemotePath) -> Result<Vec<RemoteEntry>, FtpFailure> {
        let (lines, machine) = match self.stream.mlsd(Some(directory.as_str())) {
            Ok(lines) => (lines, true),
            Err(_) => (
                self.stream.list(Some(directory.as_str())).map_err(server)?,
                false,
            ),
        };
        Ok(entries_from_listing(directory, &lines, machine))
    }

    pub fn mkdir(&mut self, path: &RemotePath) -> Result<(), FtpFailure> {
        self.stream.mkdir(path.as_str()).map_err(server)
    }

    pub fn rename(&mut self, from: &RemotePath, to: &RemotePath) -> Result<(), FtpFailure> {
        self.stream
            .rename(from.as_str(), to.as_str())
            .map_err(server)
    }

    pub fn remove_file(&mut self, path: &RemotePath) -> Result<(), FtpFailure> {
        self.stream.rm(path.as_str()).map_err(server)
    }

    pub fn remove_dir(&mut self, path: &RemotePath) -> Result<(), FtpFailure> {
        self.stream.rmdir(path.as_str()).map_err(server)
    }

    /// Download `remote` to `local`, calling `progress` with the bytes so
    /// far. Written beside `local` and renamed into place when complete.
    pub fn download(
        &mut self,
        remote: &RemotePath,
        local: &Path,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<(), FtpFailure> {
        let partial = partial_path(local);
        let mut file = std::fs::File::create(&partial)
            .map_err(|error| FtpFailure::Local(format!("{}: {error}", partial.display())))?;
        let result = (|| {
            let mut source = self
                .stream
                .retr_as_stream(remote.as_str())
                .map_err(server)?;
            let copied = copy_cancellable(&mut source, &mut file, cancel, &mut progress);
            match copied {
                Ok(()) => source.finish().map_err(server),
                Err(failure) => {
                    let _ = self.stream.abort(source);
                    Err(failure)
                }
            }
        })();
        drop(file);
        match result {
            Ok(()) => std::fs::rename(&partial, local)
                .map_err(|error| FtpFailure::Local(format!("{}: {error}", local.display()))),
            Err(failure) => {
                let _ = std::fs::remove_file(&partial);
                Err(failure)
            }
        }
    }

    /// Upload `local` to `remote`. A cancelled upload is deleted from the
    /// server, so no truncated file is left in its place.
    pub fn upload(
        &mut self,
        local: &Path,
        remote: &RemotePath,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<(), FtpFailure> {
        let mut file = std::fs::File::open(local)
            .map_err(|error| FtpFailure::Local(format!("{}: {error}", local.display())))?;
        let mut sink = self
            .stream
            .put_with_stream(remote.as_str())
            .map_err(server)?;
        match copy_cancellable(&mut file, &mut sink, cancel, &mut progress) {
            Ok(()) => sink.finish().map_err(server),
            Err(failure) => {
                let _ = self.stream.abort(sink);
                let _ = self.stream.rm(remote.as_str());
                Err(failure)
            }
        }
    }

    /// Say goodbye. Dropping the session closes it too, just less politely.
    pub fn quit(mut self) {
        let _ = self.stream.quit();
    }
}

fn copy_cancellable(
    from: &mut impl Read,
    to: &mut impl Write,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64),
) -> Result<(), FtpFailure> {
    let mut buffer = vec![0u8; CHUNK];
    let mut total = 0u64;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(FtpFailure::Cancelled);
        }
        let read = from
            .read(&mut buffer)
            .map_err(|error| FtpFailure::Connection(error.to_string()))?;
        if read == 0 {
            to.flush()
                .map_err(|error| FtpFailure::Connection(error.to_string()))?;
            return Ok(());
        }
        to.write_all(&buffer[..read])
            .map_err(|error| FtpFailure::Connection(error.to_string()))?;
        total += read as u64;
        progress(total);
    }
}

/// Where a download is written until it is complete: a hidden name beside
/// the destination, so the rename into place stays on one filesystem.
pub fn partial_path(local: &Path) -> PathBuf {
    let name = local
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    local.with_file_name(format!(".{name}.openxterm-part"))
}

/// Turn listing lines into entries under `directory`, dropping unsafe names
/// and anything past [`MAX_LISTING_ENTRIES`]. `machine` is MLSD output; else
/// Unix `ls -l` style lines, then DOS ones.
pub fn entries_from_listing(
    directory: &RemotePath,
    lines: &[String],
    machine: bool,
) -> Vec<RemoteEntry> {
    let mut entries = Vec::new();
    for line in lines {
        if entries.len() >= MAX_LISTING_ENTRIES {
            break;
        }
        let parsed = if machine {
            ListParser::parse_mlsd(line).ok()
        } else {
            ListParser::parse_posix(line)
                .or_else(|_| ListParser::parse_dos(line))
                .ok()
        };
        let Some(file) = parsed else {
            continue;
        };
        let name = file.name();
        if !listing_name_is_safe(name) {
            continue;
        }
        let joined = if directory.as_str().ends_with('/') {
            format!("{}{name}", directory.as_str())
        } else {
            format!("{}/{name}", directory.as_str())
        };
        let Ok(path) = RemotePath::new(&joined) else {
            continue;
        };
        let kind = if file.is_directory() {
            RemoteEntryKind::Directory
        } else if file.is_symlink() {
            RemoteEntryKind::Symlink
        } else {
            RemoteEntryKind::File
        };
        entries.push(
            RemoteEntry::new(path, kind)
                .with_size(file.size() as u64)
                .with_modified(file.modified()),
        );
    }
    entries
}
