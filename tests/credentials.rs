use openxterm::credentials::{
    CredentialSecret, CredentialStore, InMemoryCredentialStore, KeyringCredentialStore,
};
use openxterm::sessions::CredentialRef;

#[test]
fn in_memory_credential_store_round_trips_secret_by_opaque_reference() {
    let mut store = InMemoryCredentialStore::available();
    let reference = CredentialRef::new("keyring://openxterm/prod-api");

    store
        .store(&reference, CredentialSecret::new("s3cr3t-passphrase"))
        .expect("secret should be stored");

    let secret = store
        .lookup(&reference)
        .expect("lookup should succeed")
        .expect("secret should exist");

    assert_eq!(secret.expose(), "s3cr3t-passphrase");
    assert_eq!(format!("{secret:?}"), "[REDACTED]");
    assert_eq!(format!("{secret}"), "[REDACTED]");
    assert!(!format!("{store:?}").contains("s3cr3t-passphrase"));
}

#[test]
fn credential_store_delete_removes_secret_and_reports_availability() {
    let mut store = InMemoryCredentialStore::available();
    let reference = CredentialRef::new("keyring://openxterm/prod-api");

    assert!(store.is_available());
    assert!(!store
        .delete(&reference)
        .expect("delete should succeed when absent"));

    store
        .store(&reference, CredentialSecret::new("temporary-token"))
        .expect("secret should be stored");

    assert!(store
        .delete(&reference)
        .expect("delete should remove stored secret"));
    assert!(store
        .lookup(&reference)
        .expect("lookup after delete should succeed")
        .is_none());
}

#[test]
fn unavailable_credential_store_refuses_secret_operations() {
    let mut store = InMemoryCredentialStore::unavailable("desktop keyring is locked");
    let reference = CredentialRef::new("keyring://openxterm/prod-api");

    let error = store
        .store(&reference, CredentialSecret::new("do-not-store"))
        .expect_err("unavailable store should reject writes");

    assert_eq!(error.user_message(), "Credential storage is unavailable");
    assert!(error.diagnostic().contains("desktop keyring is locked"));
    assert!(!error.diagnostic().contains("do-not-store"));
}

#[test]
fn keyring_credential_store_maps_opaque_refs_to_service_and_account_without_leaking_secret() {
    use openxterm::credentials::{KeyringBackend, KeyringCredentialStore};
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakeKeyring {
        entries: HashMap<(String, String), String>,
    }

    impl KeyringBackend for FakeKeyring {
        fn is_available(&self) -> bool {
            true
        }

        fn set_password(
            &mut self,
            service: &str,
            account: &str,
            secret: &CredentialSecret,
        ) -> Result<(), openxterm::diagnostics::AppError> {
            self.entries.insert(
                (service.to_string(), account.to_string()),
                secret.expose().to_string(),
            );
            Ok(())
        }

        fn get_password(
            &self,
            service: &str,
            account: &str,
        ) -> Result<Option<CredentialSecret>, openxterm::diagnostics::AppError> {
            Ok(self
                .entries
                .get(&(service.to_string(), account.to_string()))
                .map(|secret| CredentialSecret::new(secret.clone())))
        }

        fn delete_password(
            &mut self,
            service: &str,
            account: &str,
        ) -> Result<bool, openxterm::diagnostics::AppError> {
            Ok(self
                .entries
                .remove(&(service.to_string(), account.to_string()))
                .is_some())
        }
    }

    let mut store = KeyringCredentialStore::with_backend(FakeKeyring::default());
    let reference = CredentialRef::new("keyring://openxterm/prod-api");

    store
        .store(&reference, CredentialSecret::new("super-secret-password"))
        .expect("keyring store should accept opaque reference");

    let secret = store
        .lookup(&reference)
        .expect("lookup should not fail")
        .expect("secret should exist");

    assert_eq!(secret.expose(), "super-secret-password");
    assert!(store.delete(&reference).expect("delete should work"));
    assert!(store
        .lookup(&reference)
        .expect("lookup should work")
        .is_none());
    assert!(!format!("{store:?}").contains("super-secret-password"));
}

#[test]
fn keyring_credential_store_rejects_non_keyring_references_before_touching_backend() {
    use openxterm::credentials::{KeyringBackend, KeyringCredentialStore};

    #[derive(Debug, Default)]
    struct PanickingBackend;

    impl KeyringBackend for PanickingBackend {
        fn is_available(&self) -> bool {
            true
        }

        fn set_password(
            &mut self,
            _service: &str,
            _account: &str,
            _secret: &CredentialSecret,
        ) -> Result<(), openxterm::diagnostics::AppError> {
            panic!("backend should not be called for invalid references")
        }

        fn get_password(
            &self,
            _service: &str,
            _account: &str,
        ) -> Result<Option<CredentialSecret>, openxterm::diagnostics::AppError> {
            panic!("backend should not be called for invalid references")
        }

        fn delete_password(
            &mut self,
            _service: &str,
            _account: &str,
        ) -> Result<bool, openxterm::diagnostics::AppError> {
            panic!("backend should not be called for invalid references")
        }
    }

    let mut store = KeyringCredentialStore::with_backend(PanickingBackend);
    let reference = CredentialRef::new("file:///tmp/plaintext-password");

    let error = store
        .store(&reference, CredentialSecret::new("never-written"))
        .expect_err("non-keyring refs should be rejected");

    assert_eq!(error.user_message(), "Credential reference is unsupported");
    assert!(error.diagnostic().contains("keyring://<service>/<account>"));
    assert!(!error.diagnostic().contains("never-written"));
}

#[test]
fn askpass_answers_password_prompts_and_refuses_everything_else() {
    use openxterm::credentials::askpass_response;
    use openxterm::sessions::CredentialRef;

    let mut store = InMemoryCredentialStore::available();
    store
        .store(
            &CredentialRef::new("keyring://openxterm/prod"),
            CredentialSecret::new("s3cret"),
        )
        .expect("store");

    assert_eq!(
        askpass_response(
            "deploy@prod.internal's password: ",
            "keyring://openxterm/prod",
            &store
        )
        .as_ref()
        .map(CredentialSecret::expose),
        Ok("s3cret")
    );
    assert_eq!(
        askpass_response(
            "Enter passphrase for key '/home/a/.ssh/id':",
            "keyring://openxterm/prod",
            &store
        )
        .as_ref()
        .map(CredentialSecret::expose),
        Ok("s3cret")
    );

    // Host-key confirmations must never be auto-answered.
    let refused = askpass_response(
        "Are you sure you want to continue connecting (yes/no/[fingerprint])?",
        "keyring://openxterm/prod",
        &store,
    );
    assert!(refused.is_err());

    // Missing secrets fail rather than printing nothing.
    assert!(askpass_response("password:", "keyring://openxterm/missing", &store).is_err());
}

/// A stored secret is still answered from the keyring without any prompt: the
/// window is a fallback, not the normal path.
#[test]
fn askpass_prefers_a_stored_secret_over_prompting() {
    use openxterm::credentials::askpass_resolve;
    use openxterm::sessions::CredentialRef;

    let mut store = InMemoryCredentialStore::available();
    store
        .store(
            &CredentialRef::new("keyring://openxterm/prod"),
            CredentialSecret::new("s3cret"),
        )
        .expect("store");

    let resolved = askpass_resolve(
        "deploy@prod.internal's password: ",
        "keyring://openxterm/prod",
        &store,
        |_| panic!("must not prompt when the keyring can answer"),
    );
    assert_eq!(
        resolved.as_ref().map(CredentialSecret::expose),
        Ok("s3cret")
    );
}

/// The dead end this fixes: a password session whose secret is missing,
/// deleted, or behind a locked keyring used to exit non-zero, and
/// SSH_ASKPASS_REQUIRE=force stops OpenSSH falling back to the tty, so there
/// was nowhere for the user to type.
#[test]
fn askpass_prompts_when_the_keyring_has_no_answer() {
    use openxterm::credentials::askpass_resolve;

    let store = InMemoryCredentialStore::available();

    // A reference that was never stored.
    let resolved = askpass_resolve(
        "password: ",
        "keyring://openxterm/never-written",
        &store,
        |_| Some(CredentialSecret::new("typed-by-hand")),
    );
    assert_eq!(
        resolved.as_ref().map(CredentialSecret::expose),
        Ok("typed-by-hand")
    );

    // And a session that deliberately stores nothing: an empty reference means
    // "ask me every time".
    let resolved = askpass_resolve("password: ", "", &store, |_| {
        Some(CredentialSecret::new("每次"))
    });
    assert_eq!(resolved.as_ref().map(CredentialSecret::expose), Ok("每次"));
}

/// Cancelling must fail the authentication rather than send an empty password.
#[test]
fn cancelling_the_prompt_fails_rather_than_answering_empty() {
    use openxterm::credentials::askpass_resolve;

    let store = InMemoryCredentialStore::available();
    let resolved = askpass_resolve("password: ", "", &store, |_| None);
    assert!(resolved.is_err());
    assert!(
        resolved.unwrap_err().contains("cancelled"),
        "the error should say the user cancelled"
    );
}

/// The guard that stops the helper approving a trust decision has to hold on
/// the interactive path too. OpenSSH routes host-key confirmations through
/// askpass, and a prompt box for one of those would be a way to accept an
/// unknown host by reflex.
#[test]
fn a_host_key_confirmation_never_reaches_a_password_box() {
    use openxterm::credentials::{askpass_resolve, prompt_requests_a_secret};

    let store = InMemoryCredentialStore::available();
    let refused = askpass_resolve(
        "Are you sure you want to continue connecting (yes/no/[fingerprint])?",
        "",
        &store,
        |_| panic!("a host-key confirmation must never open a password prompt"),
    );
    assert!(refused.is_err());

    assert!(prompt_requests_a_secret("deploy@host's password: "));
    assert!(prompt_requests_a_secret(
        "Enter passphrase for key '/home/a/.ssh/id':"
    ));
    assert!(!prompt_requests_a_secret(
        "Are you sure you want to continue connecting (yes/no)?"
    ));
}

/// A password session with no stored secret still needs the askpass handshake.
/// Without the variables OpenSSH prompts on the pty, which is what forcing
/// askpass exists to prevent.
#[test]
fn a_password_session_without_a_stored_secret_still_gets_the_askpass_handshake() {
    use openxterm::credentials::askpass_env;
    use openxterm::sessions::SessionProfile;

    let profile =
        SessionProfile::ssh("prompt-me", "app.example.com", "deploy").with_password_auth();
    assert!(profile.credential_ref.is_none());

    let env = askpass_env(&profile);
    let names: Vec<&str> = env.iter().map(|(key, _)| key.as_str()).collect();
    assert!(
        names.contains(&"SSH_ASKPASS") && names.contains(&"OPENXTERM_ASKPASS_REF"),
        "the handshake must be set up even with nothing stored, got {names:?}"
    );
    assert!(env
        .iter()
        .any(|(key, value)| key == "SSH_ASKPASS_REQUIRE" && value == "force"));
    // Empty, which is what tells the helper to go straight to the prompt.
    assert!(env
        .iter()
        .any(|(key, value)| key == "OPENXTERM_ASKPASS_REF" && value.is_empty()));
}

/// A key-based session must not acquire an askpass handshake it never had.
#[test]
fn key_sessions_get_no_askpass_environment() {
    use openxterm::credentials::askpass_env;
    use openxterm::sessions::SessionProfile;

    let profile = SessionProfile::ssh("build", "build.example.com", "ci")
        .with_identity_file("/home/ci/.ssh/id_ed25519");
    assert!(askpass_env(&profile).is_empty());
}

/// A password was once "saved" to an in-memory stand-in and gone at exit, on
/// every Linux desktop, because the keyring crate had fallen back to it without
/// a word. With no session bus there is no keyring, so anything but an error
/// here means that something else is answering.
#[cfg(target_os = "linux")]
#[test]
fn a_keyring_out_of_reach_is_an_error_and_not_a_pretend_save() {
    const INSIDE: &str = "OPENXTERM_TEST_WITHOUT_A_BUS";
    if std::env::var_os(INSIDE).is_none() {
        // In a process of its own: the bus address is the whole process's.
        let run = std::process::Command::new(std::env::current_exe().expect("this test's path"))
            .args([
                "--exact",
                "a_keyring_out_of_reach_is_an_error_and_not_a_pretend_save",
            ])
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/bus")
            .env(INSIDE, "1")
            .output()
            .expect("the test runs again without a bus");
        let said = String::from_utf8_lossy(&run.stdout);
        assert!(run.status.success(), "{said}");
        assert!(said.contains("1 passed"), "{said}");
        return;
    }

    let mut store = KeyringCredentialStore::new();
    let reference = CredentialRef::new("keyring://openxterm/prod-api");
    assert!(!store.is_available());
    store
        .store(&reference, CredentialSecret::new("s3cret"))
        .expect_err("nothing was saved");
    store.lookup(&reference).expect_err("nothing was looked up");
    store.delete(&reference).expect_err("nothing was deleted");
}

/// Through the system's real store: Windows' Credential Manager, the macOS
/// Keychain or the desktop's keyring. Run on its own, since it writes there:
/// `cargo test --test credentials -- --ignored`.
#[test]
#[ignore = "writes to this computer's real password store"]
fn a_password_goes_to_the_systems_store_and_comes_back() {
    let reference = CredentialRef::new(format!("keyring://openxterm/test-{}", std::process::id()));
    let mut store = KeyringCredentialStore::new();
    assert!(store.is_available());
    for secret in ["first", "s3cret \u{e9}\u{4e2d}"] {
        store
            .store(&reference, CredentialSecret::new(secret))
            .expect("saved");
        // Another one, so nothing can come from a copy kept in memory.
        let found = KeyringCredentialStore::new().lookup(&reference);
        assert_eq!(found.expect("read").expect("there").expose(), secret);
    }
    store.delete(&reference).expect("deleted");
    assert!(store.lookup(&reference).expect("read").is_none());
}
