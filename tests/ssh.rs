use openxterm::sessions::SessionProfile;
use openxterm::ssh::{SshCommand, SshLaunchPlan};

#[test]
fn ssh_command_builds_safe_argv_for_identity_jump_host_and_keepalive() {
    let jump = SessionProfile::ssh("bastion", "bastion.example.com", "ops")
        .with_port(2200)
        .with_identity_file("/home/alice/.ssh/bastion_ed25519");
    let profile = SessionProfile::ssh("prod", "api.internal", "deploy")
        .with_port(2222)
        .with_identity_file("/home/alice/.ssh/prod ed25519")
        .with_keepalive_seconds(30)
        .with_jump_host(jump);

    let command = SshCommand::from_profile(&profile).expect("profile should build an ssh command");

    assert_eq!(command.program(), "ssh");
    assert_eq!(
        command.argv(),
        &[
            "ssh",
            "-p",
            "2222",
            "-i",
            "/home/alice/.ssh/prod ed25519",
            "-o",
            "ServerAliveInterval=30",
            "-J",
            "ops@bastion.example.com:2200",
            "--",
            "deploy@api.internal",
        ]
    );
}

#[test]
fn launch_plan_uses_program_and_arguments_without_shell_interpolation() {
    let profile = SessionProfile::ssh("prod", "api.internal", "deploy")
        .with_identity_file("/home/alice/.ssh/prod ed25519");
    let command = SshCommand::from_profile(&profile).expect("profile should build");

    let plan = SshLaunchPlan::new(command);

    assert_eq!(plan.program(), "ssh");
    assert_eq!(
        plan.args(),
        &[
            "-p",
            "22",
            "-i",
            "/home/alice/.ssh/prod ed25519",
            "--",
            "deploy@api.internal",
        ]
    );
}

#[test]
fn ssh_command_includes_trusted_x11_forwarding_when_profile_enables_it() {
    use openxterm::sessions::X11ForwardingMode;

    let profile = SessionProfile::ssh("gui", "workstation.internal", "alice")
        .with_x11_forwarding(X11ForwardingMode::Trusted);

    let command = SshCommand::from_profile(&profile).expect("x11 profile should build");

    assert_eq!(
        command.argv(),
        &[
            "ssh",
            "-p",
            "22",
            "-Y",
            "-o",
            "ForwardX11=yes",
            "--",
            "alice@workstation.internal",
        ]
    );
}

#[test]
fn ssh_command_emits_agent_forwarding_and_compression_flags() {
    use openxterm::sessions::SessionProfile;
    use openxterm::ssh::SshCommand;

    let mut profile = SessionProfile::ssh("opts", "host.example.com", "alice");
    profile.agent_forwarding = true;
    profile.compression = true;
    let argv = SshCommand::from_profile(&profile).expect("valid profile");
    let argv = argv.argv();
    assert!(argv.contains(&"-A".to_string()));
    assert!(argv.contains(&"-C".to_string()));

    // Both default off: no flags emitted.
    let plain = SessionProfile::ssh("plain", "host.example.com", "alice");
    let argv = SshCommand::from_profile(&plain).expect("valid profile");
    assert!(!argv.argv().contains(&"-A".to_string()));
    assert!(!argv.argv().contains(&"-C".to_string()));
}

#[test]
fn command_line_is_shell_quoted_and_copy_pasteable() {
    // A plain profile joins cleanly with no needless quoting.
    let plain = SessionProfile::ssh("web", "web.example.com", "deploy").with_port(2222);
    let line = SshCommand::from_profile(&plain)
        .expect("build")
        .command_line();
    assert_eq!(line, "ssh -p 2222 -- deploy@web.example.com");

    // An identity path with a space is single-quoted so it stays one arg.
    let mut spaced = SessionProfile::ssh("w", "w.example.com", "u");
    spaced.auth_method = openxterm::sessions::AuthMethod::IdentityFile;
    spaced.identity_file = Some("/home/u/my key.pem".to_string());
    let line = SshCommand::from_profile(&spaced)
        .expect("build")
        .command_line();
    assert!(
        line.contains("-i '/home/u/my key.pem'"),
        "identity path should be quoted: {line}"
    );
    // The whole line still begins with the ssh program.
    assert!(line.starts_with("ssh "));
}

/// A cancelled askpass prompt cannot be signalled to OpenSSH: `readpass.c`
/// turns a failing helper into an empty password, and `userauth_passwd` calls
/// `read_passphrase(prompt, 0)` without `RP_ALLOW_EOF`. At the default of three
/// prompts, cancelling once reopened the prompt twice more and burned three
/// attempts against the server before disconnecting.
///
/// One prompt makes cancelling cost one attempt and close the connection.
#[test]
fn password_sessions_ask_once_so_cancelling_costs_one_attempt() {
    // A saved password session always carries a keyring reference — validate()
    // requires one (sessions.rs, MissingCredentialReference). "Ask every time"
    // means the reference exists with nothing stored under it, so the lookup
    // fails and the helper prompts.
    let profile = SessionProfile::ssh("prod", "prod.example.com", "deploy")
        .with_password_auth()
        .with_credential_ref(openxterm::sessions::CredentialRef::new(
            "keyring://openxterm/prod",
        ));
    let argv = SshCommand::from_profile(&profile)
        .expect("plan builds")
        .argv()
        .to_vec();

    let index = argv
        .iter()
        .position(|arg| arg == "NumberOfPasswordPrompts=1")
        .expect("a password session must cap its prompts");
    assert_eq!(
        argv.get(index - 1).map(String::as_str),
        Some("-o"),
        "the cap must be passed as an option, got {argv:?}"
    );
}

/// A key-based session must not acquire the cap: there is no password prompt to
/// limit, and constraining an unrelated session is how a working path breaks.
#[test]
fn key_sessions_do_not_cap_password_prompts() {
    let profile = SessionProfile::ssh("build", "build.example.com", "ci")
        .with_identity_file("/home/ci/.ssh/id_ed25519");
    let argv = SshCommand::from_profile(&profile)
        .expect("plan builds")
        .argv()
        .to_vec();
    assert!(
        !argv
            .iter()
            .any(|arg| arg.contains("NumberOfPasswordPrompts")),
        "a key session should be untouched, got {argv:?}"
    );
}

// ---- Standalone tunnels -----------------------------------------------------

fn tunnel_profile() -> SessionProfile {
    let mut profile = SessionProfile::ssh("db", "db.internal", "ops");
    profile.port_forwards = vec![
        openxterm::tunnels::PortForward::local(5432, "localhost", 5432),
        openxterm::tunnels::PortForward::dynamic(1080),
    ];
    profile
}

#[test]
fn a_tunnel_runs_no_command_and_fails_if_a_forward_cannot_bind() {
    let argv = SshCommand::tunnel_argv(&tunnel_profile()).expect("tunnel argv");

    assert_eq!(argv.first().map(String::as_str), Some("ssh"));
    assert_eq!(argv.last().map(String::as_str), Some("ops@db.internal"));
    for expected in ["-N", "-T", "ExitOnForwardFailure=yes", "-L", "-D"] {
        assert!(
            argv.iter().any(|arg| arg == expected),
            "missing {expected}: {argv:?}"
        );
    }
    // Before the destination, where ssh reads options.
    let n = argv.iter().position(|arg| arg == "-N").unwrap();
    assert!(n < argv.len() - 1);
}

/// Without a keepalive a dead link can look alive for hours, and the
/// supervisor never learns the tunnel needs restarting.
#[test]
fn a_tunnel_without_a_keepalive_gets_one() {
    let argv = SshCommand::tunnel_argv(&tunnel_profile()).expect("tunnel argv");
    assert!(argv.iter().any(|arg| arg == "ServerAliveInterval=30"));
    assert!(argv.iter().any(|arg| arg == "ServerAliveCountMax=3"));

    let mut profile = tunnel_profile();
    profile.keepalive_seconds = Some(10);
    let argv = SshCommand::tunnel_argv(&profile).expect("tunnel argv");
    let keepalives: Vec<_> = argv
        .iter()
        .filter(|arg| arg.starts_with("ServerAliveInterval="))
        .collect();
    assert_eq!(
        keepalives,
        ["ServerAliveInterval=10"],
        "the session's own setting wins"
    );
}

/// A tunnel opens no shell, so it has no use for the agent or the display.
/// Forwarding them anyway would hand the remote host access it does not need.
#[test]
fn a_tunnel_never_forwards_the_agent_or_x11() {
    let mut profile = tunnel_profile();
    profile.agent_forwarding = true;
    profile.x11_forwarding = Some(openxterm::sessions::X11ForwardingMode::Trusted);

    let argv = SshCommand::tunnel_argv(&profile).expect("tunnel argv");

    for forbidden in ["-A", "-X", "-Y", "ForwardX11=yes"] {
        assert!(
            !argv.iter().any(|arg| arg == forbidden),
            "{forbidden} in {argv:?}"
        );
    }
}

#[test]
fn a_session_without_forwards_has_nothing_to_tunnel() {
    let profile = SessionProfile::ssh("plain", "host", "ops");
    assert!(SshCommand::tunnel_argv(&profile).is_err());
}

// ---- Remote command on connect ---------------------------------------------

fn command_profile(command: &str, keep_shell: bool) -> SessionProfile {
    let mut profile = SessionProfile::ssh("box", "box.internal", "ops");
    profile.command = Some(command.to_string());
    profile.keep_shell_after_command = keep_shell;
    profile
}

#[test]
fn a_remote_command_runs_after_the_destination_on_a_pty() {
    let profile = command_profile("htop", false);
    let command = SshCommand::from_profile(&profile)
        .unwrap()
        .with_remote_command(&profile);
    let argv = command.argv();

    assert_eq!(
        &argv[argv.len() - 4..],
        ["-t", "--", "ops@box.internal", "htop"]
    );
}

/// "Do not exit after the command ends": run the command, then hand
/// over a login shell instead of closing the tab.
#[test]
fn keeping_the_shell_runs_a_login_shell_after_the_command() {
    let profile = command_profile("tail -f /var/log/syslog", true);
    let command = SshCommand::from_profile(&profile)
        .unwrap()
        .with_remote_command(&profile);

    assert_eq!(
        command.argv().last().map(String::as_str),
        Some("tail -f /var/log/syslog; exec \"${SHELL:-/bin/sh}\" -l")
    );
}

#[test]
fn a_blank_command_changes_nothing() {
    let profile = command_profile("   ", true);
    let plain = SshCommand::from_profile(&profile).unwrap();
    let with = plain.clone().with_remote_command(&profile);

    assert_eq!(with.argv(), plain.argv());
}

/// "Open terminal here": a pty, then one argument that changes into the
/// folder and hands over a login shell.
#[test]
fn starting_in_a_directory_cds_there_and_runs_a_login_shell() {
    let profile = SessionProfile::ssh("box", "box.internal", "ops");
    let command = SshCommand::from_profile(&profile)
        .unwrap()
        .starting_in("/srv/app");
    let argv = command.argv();

    assert_eq!(
        &argv[argv.len() - 4..],
        [
            "-t",
            "--",
            "ops@box.internal",
            "cd -- /srv/app; exec \"${SHELL:-/bin/sh}\" -l"
        ]
    );
}

/// A folder name is data, never shell syntax: quotes, `$` and `;` reach `cd`
/// as part of the name.
#[test]
fn a_starting_directory_is_quoted_for_the_remote_shell() {
    let profile = SessionProfile::ssh("box", "box.internal", "ops");
    let command = SshCommand::from_profile(&profile)
        .unwrap()
        .starting_in("/srv/it's $HOME; rm -rf ~");

    assert_eq!(
        command.argv().last().map(String::as_str),
        Some("cd -- '/srv/it'\\''s $HOME; rm -rf ~'; exec \"${SHELL:-/bin/sh}\" -l")
    );
}

/// The session's own remote command is not run again in the new tab.
#[test]
fn starting_in_a_directory_replaces_the_remote_command() {
    let profile = command_profile("htop", false);
    let command = SshCommand::from_profile(&profile)
        .unwrap()
        .starting_in("/tmp");

    assert!(!command.argv().iter().any(|arg| arg.contains("htop")));
    assert_eq!(command.argv().iter().filter(|arg| *arg == "-t").count(), 1);
}

/// The background connections — the shared master, a tunnel — must never
/// run the user's command: they end in the destination by construction.
#[test]
fn background_connections_ignore_the_remote_command() {
    let mut profile = command_profile("htop", true);
    profile.port_forwards = vec![openxterm::tunnels::PortForward::dynamic(1080)];

    let tunnel = SshCommand::tunnel_argv(&profile).unwrap();
    assert_eq!(tunnel.last().map(String::as_str), Some("ops@box.internal"));
    let master = SshCommand::master_argv(&profile, Some("/tmp/cm-%C"))
        .unwrap()
        .unwrap();
    assert_eq!(master.last().map(String::as_str), Some("ops@box.internal"));
}

/// The probe is wrapped in single quotes and read by the account's login
/// shell, whatever it is; csh expands `!` even inside single quotes.
#[test]
fn the_cwd_probe_survives_any_login_shell() {
    use openxterm::ssh::CWD_PROBE_SCRIPT;

    assert!(!CWD_PROBE_SCRIPT.contains('\''));
    assert!(!CWD_PROBE_SCRIPT.contains('!'));
    assert!(!CWD_PROBE_SCRIPT.contains('\n'));
}

#[test]
fn the_cwd_probe_runs_only_over_the_shared_connection() {
    use openxterm::sessions::SessionProfile;
    use openxterm::ssh::SshCommand;

    let profile = SessionProfile::ssh("web", "web.example.com", "ops");

    assert_eq!(SshCommand::cwd_probe_argv(&profile, None).unwrap(), None);
    let argv = SshCommand::cwd_probe_argv(&profile, Some("/run/u/openxterm/%C-0"))
        .unwrap()
        .expect("argv");
    assert!(argv.windows(2).any(|w| w == ["-o", "ControlMaster=no"]));
    assert!(argv.windows(2).any(|w| w == ["-o", "BatchMode=yes"]));
    assert!(argv.contains(&"-T".to_string()));
    let at = argv
        .iter()
        .position(|arg| arg == "ops@web.example.com")
        .unwrap();
    assert_eq!(at, argv.len() - 2, "the script follows the destination");
    assert!(argv[at + 1].starts_with("sh -c '"));
}

#[test]
#[ignore = "prints the probe for running by hand"]
fn print_cwd_probe() {
    println!("{}", openxterm::ssh::CWD_PROBE_SCRIPT);
}

/// Every argv a session produces ends its options with `--` right before the
/// destination, so no session field can be taken for an ssh option.
#[test]
fn every_ssh_argv_ends_its_options_before_the_destination() {
    let mut profile = SessionProfile::ssh("box", "box.internal", "ops");
    profile.port_forwards = vec![openxterm::tunnels::PortForward::local(
        8080,
        "localhost",
        80,
    )];
    profile.command = Some("htop".to_string());
    let path = Some("/run/user/1000/openxterm/%C");

    let plain = SshCommand::from_profile(&profile).unwrap().argv().to_vec();
    let multiplexed = SshCommand::from_profile_multiplexed(&profile, path)
        .unwrap()
        .argv()
        .to_vec();
    let master = SshCommand::master_argv(&profile, path).unwrap().unwrap();
    let check = SshCommand::master_check_argv(&profile, path)
        .unwrap()
        .unwrap();
    let tunnel = SshCommand::tunnel_argv(&profile).unwrap();
    let probe = SshCommand::cwd_probe_argv(&profile, path).unwrap().unwrap();
    let remote = SshCommand::from_profile(&profile)
        .unwrap()
        .with_remote_command(&profile)
        .argv()
        .to_vec();

    for argv in [
        &plain,
        &multiplexed,
        &master,
        &check,
        &tunnel,
        &probe,
        &remote,
    ] {
        let at = argv
            .iter()
            .position(|arg| arg == "ops@box.internal")
            .unwrap_or_else(|| panic!("no destination in {argv:?}"));
        assert_eq!(argv[at - 1], "--", "{argv:?}");
        assert_eq!(
            argv.iter().filter(|arg| *arg == "--").count(),
            1,
            "one terminator: {argv:?}"
        );
    }
}

#[test]
fn the_stats_probe_keeps_the_terminator_before_the_host() {
    let profile = SessionProfile::ssh("box", "box.internal", "ops");
    let (_, args) =
        openxterm::host_stats::stats_command(&SshCommand::from_profile(&profile).unwrap());
    let at = args
        .iter()
        .position(|arg| arg == "ops@box.internal")
        .unwrap();
    assert_eq!(args[at - 1], "--");
    assert!(args[..at].contains(&"BatchMode=yes".to_string()));
}

/// The shared connection carries browsing and transfers, so a peer that stops
/// answering must end it in seconds, not after TCP's timeout; measured live in
/// tests/live_ssh.rs (`a_stalled_network_…`).
#[test]
fn the_shared_connection_and_sftp_runs_notice_a_dead_peer_by_default() {
    let profile = openxterm::sessions::SessionProfile::ssh("prod", "files.internal", "deploy");
    let interval = format!(
        "ServerAliveInterval={}",
        openxterm::ssh::SshCommand::BACKGROUND_KEEPALIVE_SECONDS
    );
    let master = openxterm::ssh::SshCommand::master_argv(&profile, Some("/run/x/ctl"))
        .expect("master argv")
        .expect("multiplexed");
    assert!(master.contains(&interval), "{master:?}");
    // Still ending in the destination.
    assert_eq!(
        master.last().map(String::as_str),
        Some("deploy@files.internal")
    );

    let sftp = openxterm::sftp::SftpConnectionPlan::from_profile(&profile).expect("sftp plan");
    assert!(sftp.argv().contains(&interval), "{:?}", sftp.argv());

    // The session's own keepalive wins where it set one.
    let mut custom = profile.clone();
    custom.keepalive_seconds = Some(5);
    let master = openxterm::ssh::SshCommand::master_argv(&custom, Some("/run/x/ctl"))
        .expect("master argv")
        .expect("multiplexed");
    assert!(
        master.contains(&"ServerAliveInterval=5".to_string()),
        "{master:?}"
    );
    assert!(!master.contains(&interval), "{master:?}");
}

/// The X11 probe forwards even when the profile doesn't, keeps a profile's
/// trusted mode, never prompts, and runs over the shared connection when
/// there is one.
#[test]
fn the_x11_probe_forwards_without_prompting() {
    use openxterm::sessions::{SessionProfile, X11ForwardingMode};
    use openxterm::ssh::{SshCommand, X11_PROBE_DISPLAY, X11_PROBE_XAUTH};

    let profile = SessionProfile::ssh("web", "web.example.com", "ops");
    let argv = SshCommand::x11_probe_argv(&profile, None).unwrap();
    assert!(argv.contains(&"-X".to_string()));
    assert!(argv.contains(&"BatchMode=yes".to_string()));
    assert!(argv.contains(&"-T".to_string()));
    let command = argv.last().unwrap();
    assert!(command.contains(X11_PROBE_DISPLAY) && command.contains(X11_PROBE_XAUTH));
    let destination = argv
        .iter()
        .position(|arg| arg == "ops@web.example.com")
        .unwrap();
    assert_eq!(
        argv.len() - 1,
        destination + 1,
        "the command follows the destination"
    );

    let trusted = profile
        .clone()
        .with_x11_forwarding(X11ForwardingMode::Trusted);
    let argv = SshCommand::x11_probe_argv(&trusted, Some("/run/oxt/cm")).unwrap();
    assert!(argv.contains(&"-Y".to_string()) && !argv.contains(&"-X".to_string()));
    assert!(argv.contains(&"ControlPath=/run/oxt/cm".to_string()));
    assert!(argv.contains(&"ControlMaster=no".to_string()));
}
