use openxterm::sessions::{
    AuthMethod, CredentialRef, SessionField, SessionKind, SessionProfile, SessionValidationError,
};

#[test]
fn valid_ssh_session_profile_accepts_references_without_plaintext_secrets() {
    let profile = SessionProfile::ssh("prod api", "api.example.com", "deploy")
        .with_folder("production")
        .with_tag("api")
        .favorite()
        .with_identity_file("/home/user/.ssh/id_ed25519")
        .with_credential_ref(CredentialRef::new("keyring://openxterm/prod-api"))
        .with_terminal_profile("dark-ops")
        .with_keepalive_seconds(30);

    profile.validate().expect("profile should be valid");
    assert_eq!(profile.port, 22);
    assert_eq!(profile.auth_method, AuthMethod::IdentityFile);
    assert!(profile.favorite);
    assert!(profile.tags.contains(&"api".to_string()));
    assert!(!format!("{profile:?}").contains("password"));
}

#[test]
fn session_profile_validation_rejects_missing_name_and_host() {
    let profile = SessionProfile::ssh(" ", " ", " ");

    let errors = profile.validate().expect_err("profile should be invalid");

    assert!(errors.contains(&SessionValidationError::MissingName));
    assert!(errors.contains(&SessionValidationError::MissingHost));
    assert!(
        !errors.contains(&SessionValidationError::MissingUsername),
        "ssh takes the user from ~/.ssh/config or the local login"
    );
}

#[test]
fn session_profile_validation_rejects_invalid_port_and_keepalive() {
    let profile = SessionProfile::ssh("prod", "api.example.com", "deploy")
        .with_port(0)
        .with_keepalive_seconds(0);

    let errors = profile.validate().expect_err("profile should be invalid");

    assert!(errors.contains(&SessionValidationError::InvalidPort));
    assert!(errors.contains(&SessionValidationError::InvalidKeepalive));
}

#[test]
fn password_auth_requires_credential_reference_not_plaintext() {
    let profile = SessionProfile::ssh("prod", "api.example.com", "deploy").with_password_auth();

    let errors = profile
        .validate()
        .expect_err("password auth needs a secret reference");

    assert!(errors.contains(&SessionValidationError::MissingCredentialReference));
}

#[test]
fn proxy_jump_spec_formats_default_custom_and_ipv6_destinations() {
    assert_eq!(
        SessionProfile::ssh("bastion", "bastion.example.com", "ops").proxy_jump_spec(),
        "ops@bastion.example.com"
    );
    assert_eq!(
        SessionProfile::ssh("bastion", "bastion.example.com", "ops")
            .with_port(2200)
            .proxy_jump_spec(),
        "ops@bastion.example.com:2200"
    );
    assert_eq!(
        SessionProfile::ssh("bastion", "2001:db8::10", "ops")
            .with_port(2200)
            .proxy_jump_spec(),
        "ops@[2001:db8::10]:2200"
    );
}

#[test]
fn jump_host_profile_is_validated_with_parent_profile() {
    let jump = SessionProfile::ssh("bastion", "bastion.example.com", "ops");
    let profile = SessionProfile::ssh("prod", "api.internal", "deploy").with_jump_host(jump);

    profile
        .validate()
        .expect("profile and jump host should be valid");
}

#[test]
fn local_sessions_validate_without_a_host_or_login() {
    // The whole point of a saved local shell: no endpoint to fill in. Before
    // `kind` existed, `validate()` demanded host + username unconditionally,
    // so a local session could not be stored at all.
    let profile = SessionProfile::local("scratch shell");

    profile
        .validate()
        .expect("a named local shell should be valid on its own");
    assert_eq!(profile.kind, SessionKind::Local);
    assert!(!profile.kind.is_networked());
}

#[test]
fn local_sessions_still_need_a_name() {
    let errors = SessionProfile::local("  ")
        .validate()
        .expect_err("an unnamed session is not addressable");

    assert_eq!(errors, vec![SessionValidationError::MissingName]);
}

#[test]
fn serial_sessions_require_a_device_but_no_host() {
    let missing = SessionProfile::serial("console", "  ")
        .validate()
        .expect_err("a serial console needs a device");
    assert_eq!(missing, vec![SessionValidationError::MissingDevice]);

    SessionProfile::serial("console", "/dev/ttyUSB0")
        .validate()
        .expect("device is the only endpoint a serial session needs");
}

#[test]
fn host_only_kinds_do_not_demand_a_username() {
    // Telnet, raw sockets, VNC and RDP all let the far end prompt for a
    // login, so insisting on a username here would block valid sessions.
    for kind in [
        SessionKind::Telnet,
        SessionKind::RawSocket,
        SessionKind::Vnc,
        SessionKind::Rdp,
    ] {
        let profile = SessionProfile::ssh("box", "10.0.0.5", "").with_kind(kind);

        profile
            .validate()
            .unwrap_or_else(|errors| panic!("{kind:?} should validate on host alone: {errors:?}"));
        assert!(
            !profile.requires_field(SessionField::Username),
            "{kind:?} must not require a username"
        );
        assert!(profile.requires_field(SessionField::Host));
    }
}

#[test]
fn ssh_and_sftp_still_require_a_host_but_not_a_username() {
    for kind in [SessionKind::Ssh, SessionKind::Sftp, SessionKind::Rsh] {
        let errors = SessionProfile::ssh("box", " ", " ")
            .with_kind(kind)
            .validate()
            .expect_err("{kind:?} needs an endpoint");

        assert!(
            errors.contains(&SessionValidationError::MissingHost),
            "{kind:?}"
        );
        assert!(
            !errors.contains(&SessionValidationError::MissingUsername),
            "{kind:?}"
        );
    }
}

/// With no username the destination is the bare host, so OpenSSH applies
/// `~/.ssh/config`'s `User` or the local login, never an empty `@host`.
#[test]
fn a_blank_username_leaves_the_user_to_openssh() {
    let profile = SessionProfile::ssh("box", "box.example.com", "  ");
    assert_eq!(profile.destination(), "box.example.com");
    assert_eq!(
        SessionProfile::ssh("box", "box.example.com", "ops").destination(),
        "ops@box.example.com"
    );

    let jump = SessionProfile::ssh("bastion", "bastion.example.com", "").with_port(2200);
    assert_eq!(jump.proxy_jump_spec(), "bastion.example.com:2200");
}

/// Host and username become command-line arguments. A leading dash would be
/// read as an option, and `-oProxyCommand=...` runs a command on connect.
#[test]
fn a_host_or_username_that_looks_like_an_option_is_refused() {
    let user = SessionProfile::ssh("x", "example.com", "-oProxyCommand=id");
    assert!(user
        .validate()
        .expect_err("dash username")
        .contains(&SessionValidationError::InvalidUsername));

    let host = SessionProfile::ssh("x", "-oProxyCommand=id", "ops");
    assert!(host
        .validate()
        .expect_err("dash host")
        .contains(&SessionValidationError::InvalidHost));

    for bad_host in ["a b.example.com", "host\nProxyCommand", "tab\there"] {
        assert!(
            SessionProfile::ssh("x", bad_host, "ops")
                .validate()
                .is_err(),
            "{bad_host:?}"
        );
    }
    assert!(SessionProfile::ssh("x", "example.com", "ops\u{7}")
        .validate()
        .is_err());
}

#[test]
fn ordinary_hosts_and_usernames_still_validate() {
    for (host, user) in [
        ("example.com", "ops"),
        ("10.0.0.5", "deploy-bot"),
        ("fe80::1", "first.last"),
        ("box.example.com", "user@corp.example.com"),
        ("box.example.com", ""),
    ] {
        assert!(
            SessionProfile::ssh("x", host, user).validate().is_ok(),
            "{host} {user}"
        );
    }
}

/// A jump host is validated as a profile too, so its fields are held to the
/// same rule.
#[test]
fn a_jump_host_that_looks_like_an_option_is_refused() {
    let jump = SessionProfile::ssh("j", "bastion.example.com", "-oProxyCommand=id");
    let profile = SessionProfile::ssh("x", "example.com", "ops").with_jump_host(jump);
    assert!(profile
        .validate()
        .expect_err("dash jump user")
        .contains(&SessionValidationError::InvalidJumpHost));
}

#[test]
fn non_ssh_kinds_skip_ssh_only_validation() {
    // Password auth, keepalive, port forwards and jump hosts are SSH
    // transport concepts. A serial console carrying leftover values from a
    // retyped form must not be rejected for them.
    let mut profile = SessionProfile::serial("console", "/dev/ttyS0").with_password_auth();
    profile.keepalive_seconds = Some(0);
    profile.port = 0;

    profile
        .validate()
        .expect("SSH-only checks should not apply to a serial session");
}

#[test]
fn a_kind_never_requires_a_field_it_does_not_show() {
    // `fields()` drives the wizard's layout and `required_fields()` drives its
    // validation; a required-but-hidden field would be unfixable in the UI.
    for kind in SessionKind::ALL {
        for field in kind.required_fields() {
            assert!(
                kind.shows(*field),
                "{kind:?} requires {field:?} but never shows it"
            );
        }
    }
}

#[test]
fn every_kind_has_a_label_description_and_field_list() {
    for kind in SessionKind::ALL {
        assert!(!kind.label().is_empty(), "{kind:?} label");
        assert!(!kind.description().is_empty(), "{kind:?} description");
        assert!(
            !kind.fields().is_empty(),
            "{kind:?} should offer some input"
        );
        // A port field must either come prefilled or be flagged as required.
        // Otherwise the wizard shows a blank the user has no way to know
        // matters, and the connection fails with port 0.
        if kind.shows(SessionField::Port) {
            assert!(
                kind.default_port().is_some() || kind.requires(SessionField::Port),
                "{kind:?} offers a port with neither a default nor a requirement"
            );
        }
    }
}

#[test]
fn legacy_profiles_without_a_kind_load_as_ssh() {
    // sessions.json written before typed sessions existed has no `kind` key,
    // and every one of those entries was an SSH session.
    let profile: SessionProfile = serde_json::from_str(
        r#"{"name":"legacy","host":"api.example.com","username":"deploy","port":22}"#,
    )
    .expect("legacy profile should still parse");

    assert_eq!(profile.kind, SessionKind::Ssh);
    profile.validate().expect("legacy profile stays valid");
}

#[test]
fn session_kind_variant_names_are_stable_on_disk() {
    // Renaming a variant would orphan saved sessions.
    for (kind, expected) in [
        (SessionKind::Ssh, "\"ssh\""),
        (SessionKind::Sftp, "\"sftp\""),
        (SessionKind::Telnet, "\"telnet\""),
        (SessionKind::Rsh, "\"rsh\""),
        (SessionKind::RawSocket, "\"raw_socket\""),
        (SessionKind::Serial, "\"serial\""),
        (SessionKind::Vnc, "\"vnc\""),
        (SessionKind::Rdp, "\"rdp\""),
        (SessionKind::Local, "\"local\""),
    ] {
        let encoded = serde_json::to_string(&kind).expect("kind should serialize");
        assert_eq!(encoded, expected);
        let decoded: SessionKind =
            serde_json::from_str(expected).expect("kind should round-trip from disk");
        assert_eq!(decoded, kind);
    }
}

#[test]
fn local_session_settings_round_trip_through_json() {
    let mut profile = SessionProfile::local("build shell");
    profile.command = Some("/usr/bin/fish -l".to_string());
    profile.working_directory = Some("/home/user/src".to_string());
    profile.color = Some([12, 200, 90]);

    let encoded = serde_json::to_string(&profile).expect("serialize");
    let decoded: SessionProfile = serde_json::from_str(&encoded).expect("deserialize");

    assert_eq!(decoded, profile);
    assert_eq!(decoded.command.as_deref(), Some("/usr/bin/fish -l"));
    assert_eq!(decoded.working_directory.as_deref(), Some("/home/user/src"));
}
