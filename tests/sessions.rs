#[test]
fn only_the_ssh_speaking_kinds_can_be_browsed_over_sftp() {
    use openxterm::sessions::SessionKind;

    assert!(SessionKind::Ssh.supports_sftp());
    assert!(SessionKind::Sftp.supports_sftp());
    // Telnet, rsh and a raw socket have no file-transfer channel; a serial
    // console and a local shell have no *remote* filesystem to browse; VNC and
    // RDP hand off to another client entirely. Offering the pane for any of
    // them would be offering something that cannot connect.
    for kind in [
        SessionKind::Telnet,
        SessionKind::Rsh,
        SessionKind::RawSocket,
        SessionKind::Serial,
        SessionKind::Vnc,
        SessionKind::Rdp,
        SessionKind::Local,
    ] {
        assert!(!kind.supports_sftp(), "{kind:?} cannot do sftp");
    }
}

#[test]
fn an_ssh_session_keeps_its_remote_command_and_a_retyped_one_drops_it() {
    use openxterm::sessions::{SessionField, SessionKind, SessionProfile};

    assert!(SessionKind::Ssh.shows(SessionField::Command));
    assert!(SessionKind::Ssh.shows(SessionField::KeepShellAfterCommand));
    assert!(!SessionKind::Telnet.shows(SessionField::KeepShellAfterCommand));

    let mut profile = SessionProfile::ssh("box", "box.internal", "ops");
    profile.command = Some("htop".into());
    profile.keep_shell_after_command = true;
    profile.normalize_for_kind();
    assert_eq!(profile.command.as_deref(), Some("htop"));
    assert!(profile.keep_shell_after_command);

    profile.kind = SessionKind::Telnet;
    profile.normalize_for_kind();
    assert_eq!(profile.command, None);
    assert!(!profile.keep_shell_after_command);
}

/// Sessions saved before the setting existed still load.
#[test]
fn a_profile_without_the_keep_shell_setting_still_loads() {
    let mut value =
        serde_json::to_value(openxterm::sessions::SessionProfile::ssh("a", "h", "u")).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .remove("keep_shell_after_command");
    let profile: openxterm::sessions::SessionProfile = serde_json::from_value(value).unwrap();
    assert!(!profile.keep_shell_after_command);
}

/// "Start at launch" means nothing without forwards to bring up; clearing
/// the forwards clears it, so a later edit adding forwards does not start a
/// tunnel the user never asked for.
#[test]
fn start_tunnel_at_launch_is_cleared_with_the_forwards() {
    let mut profile = openxterm::sessions::SessionProfile::ssh("db", "db.host", "u");
    profile.start_tunnel_at_launch = true;

    profile.normalize_for_kind();

    assert!(!profile.start_tunnel_at_launch);
}
