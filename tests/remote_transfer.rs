//! Which protocol, endpoint and identity a session's files are reached
//! through.

use openxterm::controllers::remote_transfer::{
    endpoint, identity_line, insecurity_warning, FTPS_IMPLICIT_PORT, FTP_PORT,
};
use openxterm::sessions::{
    CredentialRef, FileTransfer, SessionKind, SessionProfile, TransferProtocol,
};

fn ssh_session() -> SessionProfile {
    let mut profile = SessionProfile::ssh("box", "box.example.com", "alice");
    profile.port = 2222;
    profile.credential_ref = Some(CredentialRef::new("ssh-secret"));
    profile
}

#[test]
fn an_existing_ssh_session_uses_sftp_as_its_own_login() {
    let endpoint = endpoint(&ssh_session()).expect("ssh has files");
    assert_eq!(endpoint.protocol, TransferProtocol::Sftp);
    assert_eq!(endpoint.host, "box.example.com");
    assert_eq!(endpoint.port, 2222);
    assert_eq!(endpoint.username, "alice");
    assert_eq!(endpoint.credential, Some(CredentialRef::new("ssh-secret")));
    assert_eq!(
        identity_line(&endpoint),
        "SFTP \u{00b7} alice@box.example.com:2222"
    );
}

#[test]
fn ftp_never_borrows_the_ssh_port_or_secret() {
    let mut profile = ssh_session();
    profile.file_transfer.protocol = TransferProtocol::Ftps;
    let endpoint = endpoint(&profile).unwrap();
    assert_eq!(endpoint.port, FTP_PORT, "not the SSH port");
    assert_eq!(endpoint.credential, None, "not the SSH credential");
    assert_eq!(endpoint.host, "box.example.com");
    assert_eq!(endpoint.username, "alice");
}

#[test]
fn a_saved_transfer_identity_is_what_ftp_uses() {
    let mut profile = ssh_session();
    profile.file_transfer = FileTransfer {
        protocol: TransferProtocol::Ftps,
        host: Some("files.example.com".into()),
        port: None,
        username: Some("uploads".into()),
        credential_ref: Some(CredentialRef::new("ftp-secret")),
        implicit_tls: true,
        trusted_certificate: None,
    };
    let endpoint = endpoint(&profile).unwrap();
    assert_eq!(endpoint.host, "files.example.com");
    assert_eq!(endpoint.port, FTPS_IMPLICIT_PORT);
    assert_eq!(endpoint.username, "uploads");
    assert_eq!(endpoint.credential, Some(CredentialRef::new("ftp-secret")));
    assert_eq!(
        identity_line(&endpoint),
        "FTPS \u{00b7} uploads@files.example.com:990"
    );
    // Blank overrides fall back rather than connecting to "".
    profile.file_transfer.host = Some("  ".into());
    profile.file_transfer.port = Some(2121);
    assert_eq!(endpoint_host(&profile), "box.example.com");
    assert_eq!(endpoint_port(&profile), 2121);
}

fn endpoint_host(profile: &SessionProfile) -> String {
    endpoint(profile).unwrap().host
}

fn endpoint_port(profile: &SessionProfile) -> u16 {
    endpoint(profile).unwrap().port
}

#[test]
fn only_plain_ftp_carries_the_insecurity_warning() {
    assert!(insecurity_warning(TransferProtocol::Ftp)
        .unwrap()
        .contains("unencrypted"));
    assert_eq!(insecurity_warning(TransferProtocol::Ftps), None);
    assert_eq!(insecurity_warning(TransferProtocol::Sftp), None);
}

#[test]
fn sessions_without_remote_files_have_no_endpoint() {
    for kind in [SessionKind::Telnet, SessionKind::Serial, SessionKind::Local] {
        let mut profile = ssh_session();
        profile.kind = kind;
        assert_eq!(endpoint(&profile), None, "{kind:?}");
    }
}

#[test]
fn profiles_saved_before_ftp_existed_load_as_sftp() {
    let mut value = serde_json::to_value(ssh_session()).unwrap();
    value.as_object_mut().unwrap().remove("file_transfer");
    let profile: SessionProfile = serde_json::from_value(value).unwrap();
    assert_eq!(profile.file_transfer, FileTransfer::default());
    assert_eq!(profile.file_transfer.protocol, TransferProtocol::Sftp);
}

#[test]
fn no_password_field_exists_to_be_saved() {
    let mut profile = ssh_session();
    profile.file_transfer.protocol = TransferProtocol::Ftp;
    profile.file_transfer.credential_ref = Some(CredentialRef::new("ftp-secret"));
    let saved = serde_json::to_string(&profile).unwrap();
    assert!(saved.contains("\"credential_ref\":\"ftp-secret\""));
    assert!(!saved.to_lowercase().contains("password\""));
}

mod form {
    use openxterm::controllers::remote_transfer::{
        settings_from_form, transfer_keyring_reference, TransferForm,
    };
    use openxterm::sessions::{CredentialRef, FileTransfer, TransferProtocol};

    fn ftps(host: &str) -> TransferForm {
        TransferForm {
            protocol: TransferProtocol::Ftps,
            host: host.into(),
            ..TransferForm::default()
        }
    }

    #[test]
    fn choosing_sftp_keeps_nothing() {
        let before = settings_from_form(&ftps("files"), &FileTransfer::default(), "box").unwrap();
        let after = settings_from_form(&TransferForm::default(), &before, "box").unwrap();
        assert_eq!(after, FileTransfer::default());
    }

    #[test]
    fn ftp_gets_a_keyring_reference_of_its_own() {
        let saved = settings_from_form(&ftps(""), &FileTransfer::default(), "my box").unwrap();
        assert_eq!(
            saved.credential_ref,
            Some(CredentialRef::new("keyring://openxterm/my-box/ftp"))
        );
        assert_eq!(
            saved.credential_ref,
            Some(transfer_keyring_reference("my box"))
        );
        assert_eq!(saved.host, None, "blank is the session's own host");
        // A second save keeps the first reference, even if the name changed.
        let again = settings_from_form(&ftps(""), &saved, "renamed").unwrap();
        assert_eq!(again.credential_ref, saved.credential_ref);
    }

    #[test]
    fn a_trusted_certificate_does_not_follow_the_session_to_another_server() {
        let mut before =
            settings_from_form(&ftps("files"), &FileTransfer::default(), "box").unwrap();
        before.trusted_certificate = Some("ab".repeat(32));
        let kept = settings_from_form(&ftps("files"), &before, "box").unwrap();
        assert_eq!(kept.trusted_certificate, before.trusted_certificate);
        for (case, form) in [
            ("host", ftps("other")),
            (
                "port",
                TransferForm {
                    port: "2121".into(),
                    ..ftps("files")
                },
            ),
            (
                "tls mode",
                TransferForm {
                    implicit_tls: true,
                    ..ftps("files")
                },
            ),
            (
                "protocol",
                TransferForm {
                    protocol: TransferProtocol::Ftp,
                    ..ftps("files")
                },
            ),
        ] {
            let saved = settings_from_form(&form, &before, "box").unwrap();
            assert_eq!(saved.trusted_certificate, None, "{case}");
        }
    }

    #[test]
    fn implicit_tls_is_only_for_ftps_and_bad_input_is_refused() {
        let plain = TransferForm {
            protocol: TransferProtocol::Ftp,
            implicit_tls: true,
            ..TransferForm::default()
        };
        assert!(
            !settings_from_form(&plain, &FileTransfer::default(), "box")
                .unwrap()
                .implicit_tls
        );
        for port in ["0", "70000", "ftp"] {
            let form = TransferForm {
                port: port.into(),
                ..ftps("files")
            };
            assert!(
                settings_from_form(&form, &FileTransfer::default(), "box").is_err(),
                "{port}"
            );
        }
        assert!(settings_from_form(&ftps("a b"), &FileTransfer::default(), "box").is_err());
    }

    #[test]
    fn the_form_round_trips_the_settings() {
        let saved = settings_from_form(
            &TransferForm {
                protocol: TransferProtocol::Ftps,
                host: "files".into(),
                port: "2121".into(),
                username: "up".into(),
                implicit_tls: false,
            },
            &FileTransfer::default(),
            "box",
        )
        .unwrap();
        let form = TransferForm::from_settings(&saved);
        assert_eq!(settings_from_form(&form, &saved, "box").unwrap(), saved);
    }
}

#[test]
fn the_protocol_is_saved_in_snake_case_and_the_old_spelling_still_loads() {
    assert_eq!(
        serde_json::to_string(&TransferProtocol::Ftps).unwrap(),
        "\"ftps\""
    );
    for (text, protocol) in [
        ("\"ftp\"", TransferProtocol::Ftp),
        ("\"Ftp\"", TransferProtocol::Ftp),
        ("\"Ftps\"", TransferProtocol::Ftps),
        ("\"sftp\"", TransferProtocol::Sftp),
    ] {
        assert_eq!(
            serde_json::from_str::<TransferProtocol>(text).unwrap(),
            protocol
        );
    }
}
