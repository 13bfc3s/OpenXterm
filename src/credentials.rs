use std::collections::HashMap;
use std::fmt::{Debug, Display, Formatter};
use std::sync::Arc;

use keyring_core::api::CredentialStoreApi;
use keyring_core::Entry;
use zeroize::Zeroizing;

#[cfg(target_os = "macos")]
use apple_native_keyring_store::keychain::Store;
#[cfg(windows)]
use windows_native_keyring_store::Store;
#[cfg(target_os = "linux")]
use zbus_secret_service_keyring_store::Store;

use crate::diagnostics::{AppError, ErrorKind};
use crate::sessions::{AuthMethod, CredentialRef, SessionProfile};

/// A password or passphrase. Wiped from memory when it is dropped.
#[derive(Clone, Eq, PartialEq)]
pub struct CredentialSecret(Zeroizing<String>);

impl CredentialSecret {
    /// Takes a `String` over as it is. Of anything else it makes a copy, and
    /// the original is the caller's to wipe.
    pub fn new(secret: impl Into<String>) -> Self {
        Self(Zeroizing::new(secret.into()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Debug for CredentialSecret {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

impl Display for CredentialSecret {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

pub trait CredentialStore {
    fn is_available(&self) -> bool;
    fn store(
        &mut self,
        reference: &CredentialRef,
        secret: CredentialSecret,
    ) -> Result<(), AppError>;
    fn lookup(&self, reference: &CredentialRef) -> Result<Option<CredentialSecret>, AppError>;
    fn delete(&mut self, reference: &CredentialRef) -> Result<bool, AppError>;
}

#[derive(Clone)]
pub struct InMemoryCredentialStore {
    available: Result<(), String>,
    secrets: HashMap<String, CredentialSecret>,
}

impl InMemoryCredentialStore {
    pub fn available() -> Self {
        Self {
            available: Ok(()),
            secrets: HashMap::new(),
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: Err(reason.into()),
            secrets: HashMap::new(),
        }
    }

    fn require_available(&self) -> Result<(), AppError> {
        self.available.as_ref().map(|_| ()).map_err(|reason| {
            AppError::new(ErrorKind::Storage, "Credential storage is unavailable")
                .with_diagnostic(reason.clone())
        })
    }
}

impl Debug for InMemoryCredentialStore {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("InMemoryCredentialStore")
            .field("available", &self.available.is_ok())
            .field("secret_count", &self.secrets.len())
            .finish()
    }
}

impl CredentialStore for InMemoryCredentialStore {
    fn is_available(&self) -> bool {
        self.available.is_ok()
    }

    fn store(
        &mut self,
        reference: &CredentialRef,
        secret: CredentialSecret,
    ) -> Result<(), AppError> {
        self.require_available()?;
        self.secrets.insert(reference.as_str().to_string(), secret);
        Ok(())
    }

    fn lookup(&self, reference: &CredentialRef) -> Result<Option<CredentialSecret>, AppError> {
        self.require_available()?;
        Ok(self.secrets.get(reference.as_str()).cloned())
    }

    fn delete(&mut self, reference: &CredentialRef) -> Result<bool, AppError> {
        self.require_available()?;
        Ok(self.secrets.remove(reference.as_str()).is_some())
    }
}

pub trait KeyringBackend {
    fn is_available(&self) -> bool;
    fn set_password(
        &mut self,
        service: &str,
        account: &str,
        secret: &CredentialSecret,
    ) -> Result<(), AppError>;
    fn get_password(
        &self,
        service: &str,
        account: &str,
    ) -> Result<Option<CredentialSecret>, AppError>;
    fn delete_password(&mut self, service: &str, account: &str) -> Result<bool, AppError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DesktopKeyringBackend;

/// What else an item is saved with. Only the Secret Service has such marks.
#[cfg(target_os = "linux")]
fn marks<'a>(label: &'a str) -> Option<HashMap<&'a str, &'a str>> {
    Some(HashMap::from([("target", COLLECTION), ("label", label)]))
}

#[cfg(not(target_os = "linux"))]
fn marks<'a>(_label: &'a str) -> Option<HashMap<&'a str, &'a str>> {
    None
}

/// The collection a secret is kept in, which is also written on the item.
///
/// OpenXterm 0.5.0 and older look for this mark first, and cannot read an item
/// without it while the keyring is locked, so new items keep it.
#[cfg(target_os = "linux")]
const COLLECTION: &str = "default";

/// The desktop's keyring, connected to for one operation.
///
/// A connection kept for longer would not survive the keyring restarting.
struct Keyring<'a> {
    store: Arc<Store>,
    service: &'a str,
    account: &'a str,
}

impl<'a> Keyring<'a> {
    fn connect(service: &'a str, account: &'a str) -> keyring_core::Result<Self> {
        Ok(Self {
            store: Store::new()?,
            service,
            account,
        })
    }

    /// The entry as OpenXterm writes it, whether or not it exists yet.
    fn ours(&self) -> keyring_core::Result<Entry> {
        let label = format!("{}@{}", self.account, self.service);
        self.store
            .build(self.service, self.account, marks(&label).as_ref())
    }

    /// The saved entry: ours, or else one another program made without the
    /// collection's mark.
    fn saved(&self) -> keyring_core::Result<Entry> {
        match self.ours()?.get_credential() {
            Err(keyring_core::Error::NoEntry) => self
                .store
                .build(self.service, self.account, None)?
                .get_credential(),
            found => found,
        }
    }

    fn set(&self, secret: &str) -> keyring_core::Result<()> {
        match self.saved() {
            Err(keyring_core::Error::NoEntry) => self.ours()?.set_password(secret),
            saved => saved?.set_password(secret),
        }
    }
}

impl KeyringBackend for DesktopKeyringBackend {
    fn is_available(&self) -> bool {
        Store::new().is_ok()
    }

    fn set_password(
        &mut self,
        service: &str,
        account: &str,
        secret: &CredentialSecret,
    ) -> Result<(), AppError> {
        Keyring::connect(service, account)
            .and_then(|keyring| keyring.set(secret.expose()))
            .map_err(keyring_error)
    }

    fn get_password(
        &self,
        service: &str,
        account: &str,
    ) -> Result<Option<CredentialSecret>, AppError> {
        match Keyring::connect(service, account).and_then(|keyring| keyring.saved()?.get_password())
        {
            Ok(secret) => Ok(Some(CredentialSecret::new(secret))),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(error) => Err(keyring_error(error)),
        }
    }

    fn delete_password(&mut self, service: &str, account: &str) -> Result<bool, AppError> {
        match Keyring::connect(service, account)
            .and_then(|keyring| keyring.saved()?.delete_credential())
        {
            Ok(()) => Ok(true),
            Err(keyring_core::Error::NoEntry) => Ok(false),
            Err(error) => Err(keyring_error(error)),
        }
    }
}

pub struct KeyringCredentialStore<B = DesktopKeyringBackend> {
    backend: B,
}

impl KeyringCredentialStore<DesktopKeyringBackend> {
    pub fn new() -> Self {
        Self::with_backend(DesktopKeyringBackend)
    }
}

impl Default for KeyringCredentialStore<DesktopKeyringBackend> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B> KeyringCredentialStore<B>
where
    B: KeyringBackend,
{
    pub fn with_backend(backend: B) -> Self {
        Self { backend }
    }
}

impl<B> Debug for KeyringCredentialStore<B>
where
    B: KeyringBackend,
{
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("KeyringCredentialStore")
            .field("available", &self.backend.is_available())
            .finish_non_exhaustive()
    }
}

impl<B> CredentialStore for KeyringCredentialStore<B>
where
    B: KeyringBackend,
{
    fn is_available(&self) -> bool {
        self.backend.is_available()
    }

    fn store(
        &mut self,
        reference: &CredentialRef,
        secret: CredentialSecret,
    ) -> Result<(), AppError> {
        let (service, account) = parse_keyring_reference(reference)?;
        self.backend.set_password(&service, &account, &secret)
    }

    fn lookup(&self, reference: &CredentialRef) -> Result<Option<CredentialSecret>, AppError> {
        let (service, account) = parse_keyring_reference(reference)?;
        self.backend.get_password(&service, &account)
    }

    fn delete(&mut self, reference: &CredentialRef) -> Result<bool, AppError> {
        let (service, account) = parse_keyring_reference(reference)?;
        self.backend.delete_password(&service, &account)
    }
}

fn parse_keyring_reference(reference: &CredentialRef) -> Result<(String, String), AppError> {
    let value = reference.as_str();
    let Some(rest) = value.strip_prefix("keyring://") else {
        return Err(unsupported_reference());
    };
    let Some((service, account)) = rest.split_once('/') else {
        return Err(unsupported_reference());
    };
    if service.trim().is_empty() || account.trim().is_empty() || account.contains('/') {
        return Err(unsupported_reference());
    }
    Ok((service.to_string(), account.to_string()))
}

fn unsupported_reference() -> AppError {
    AppError::new(
        ErrorKind::Configuration,
        "Credential reference is unsupported",
    )
    .with_diagnostic("expected opaque keyring://<service>/<account> reference")
}

fn keyring_error(error: keyring_core::Error) -> AppError {
    AppError::new(ErrorKind::Storage, "Credential storage operation failed")
        .with_diagnostic(error.to_string())
}

/// The environment OpenSSH needs in order to call back into this binary for a
/// stored secret, or empty when the session does not use one.
///
/// Both the interactive terminal path and the SFTP batch path need this. It
/// used to be built inline for terminal tabs only, which is why a
/// password-authenticated session could open a shell but could not list a
/// remote directory or run a transfer.
///
/// `SSH_ASKPASS_REQUIRE=force` is deliberate: without it OpenSSH prefers the
/// controlling terminal, which would put the password on the pty.
pub fn askpass_env(profile: &SessionProfile) -> Vec<(String, String)> {
    if profile.auth_method != AuthMethod::Password {
        return Vec::new();
    }
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    // An empty reference is meaningful: the session stores no secret and wants
    // to be asked every time. The variable still has to be set, because its
    // presence is what puts the helper into askpass mode -- and without the
    // handshake ssh would fall back to prompting on the pty, which is the thing
    // SSH_ASKPASS_REQUIRE=force exists to prevent.
    let reference = profile
        .credential_ref
        .as_ref()
        .map(|reference| reference.as_str().to_string())
        .unwrap_or_default();
    vec![
        ("SSH_ASKPASS".to_string(), exe.display().to_string()),
        ("SSH_ASKPASS_REQUIRE".to_string(), "force".to_string()),
        ("OPENXTERM_ASKPASS_REF".to_string(), reference),
    ]
}

/// Answer an `SSH_ASKPASS` invocation. OpenSSH passes the prompt text as
/// the helper's argument; only password/passphrase prompts are answered
/// from the credential store. Anything else (host-key confirmations,
/// arbitrary questions) is refused so the helper can never silently
/// approve a trust decision.
pub fn askpass_response(
    prompt: &str,
    reference: &str,
    store: &impl CredentialStore,
) -> Result<CredentialSecret, String> {
    if !prompt_requests_a_secret(prompt) {
        return Err(format!("refusing to answer non-password prompt: {prompt}"));
    }
    let reference = CredentialRef::new(reference);
    store
        .lookup(&reference)
        .map_err(|error| error.user_message().to_string())?
        .ok_or_else(|| format!("no stored secret for {}", reference.as_str()))
}

/// Whether OpenSSH is asking for a password or passphrase, as opposed to
/// anything else it might route through `SSH_ASKPASS`.
///
/// This is the guard that keeps the helper from becoming a way to approve a
/// trust decision. OpenSSH also asks host-key confirmations
/// ("Are you sure you want to continue connecting?") through askpass, and a
/// helper that answered those would silently accept unknown hosts. It applies
/// to the interactive path too, so a prompt that is not about a secret never
/// reaches a password box.
pub fn prompt_requests_a_secret(prompt: &str) -> bool {
    let lowered = prompt.to_lowercase();
    lowered.contains("password") || lowered.contains("passphrase")
}

/// Answer an askpass prompt, falling back to `ask` when nothing is stored.
///
/// `reference` may be empty, which means the session deliberately stores no
/// secret and expects to be asked every time. A non-empty reference that the
/// keyring cannot answer -- deleted, locked, never saved -- also falls through
/// to `ask` rather than failing, which is what used to make a password session
/// a dead end.
///
/// `ask` returns `None` when the user cancels.
pub fn askpass_resolve(
    prompt: &str,
    reference: &str,
    store: &impl CredentialStore,
    ask: impl FnOnce(&str) -> Option<CredentialSecret>,
) -> Result<CredentialSecret, String> {
    if !prompt_requests_a_secret(prompt) {
        return Err(format!("refusing to answer non-password prompt: {prompt}"));
    }

    if !reference.trim().is_empty() {
        let stored = store
            .lookup(&CredentialRef::new(reference))
            .map_err(|error| error.user_message().to_string())?;
        if let Some(secret) = stored {
            return Ok(secret);
        }
    }

    ask(prompt).ok_or_else(|| "cancelled at the password prompt".to_string())
}
