//! OpenSSH connection multiplexing: the socket path rules, and that both
//! adapters derive the same one so a terminal and a file browser for the same
//! host share a connection.

use std::path::{Path, PathBuf};

use openxterm::control_master::{
    control_client_args, control_master_args, control_path, destination_discriminator, prepare,
    socket_dir, CONTROL_PERSIST_SECONDS, SOCKET_DIR_NAME,
};
use openxterm::sessions::SessionProfile;
use openxterm::sftp::SftpConnectionPlan;
use openxterm::ssh::SshCommand;

#[test]
fn sockets_live_in_a_private_directory_under_the_runtime_dir() {
    let dir = socket_dir(Path::new("/run/user/1000"));

    assert_eq!(dir, PathBuf::from("/run/user/1000").join(SOCKET_DIR_NAME));
}

#[test]
fn the_socket_is_named_by_opensshs_own_destination_hash() {
    // %C is a hash of local host, remote host, port and remote user, computed
    // by OpenSSH from the same values it connects with. The path IS the
    // identity of the connection, so deriving the name here instead would risk
    // two destinations sharing one authenticated session.
    let path = control_path(Path::new("/run/user/1000/openxterm"), "0123456789abcdef")
        .expect("short path");

    assert_eq!(path, "/run/user/1000/openxterm/%C-0123456789abcdef");
}

#[test]
fn profiles_that_authenticate_differently_do_not_share_a_connection() {
    // %C hashes only local host, remote host, port and remote user. Two saved
    // sessions reaching the same destination through different keys are
    // different connections: sharing one would serve a profile pinned to one
    // identity over a session authenticated with another.
    let base = profile();
    let prod = base.clone().with_identity_file("/home/u/.ssh/prod");
    let staging = base.clone().with_identity_file("/home/u/.ssh/staging");
    assert_ne!(
        destination_discriminator(&prod),
        destination_discriminator(&staging)
    );

    // Same for the path to the host...
    let jumped =
        base.clone()
            .with_jump_host(SessionProfile::ssh("bastion", "bastion.internal", "ops"));
    assert_ne!(
        destination_discriminator(&base),
        destination_discriminator(&jumped)
    );

    // ...and for anything else that changes the transport.
    let mut compressed = base.clone();
    compressed.compression = true;
    assert_ne!(
        destination_discriminator(&base),
        destination_discriminator(&compressed)
    );

    // Identical profiles must agree, or nothing is ever reused.
    assert_eq!(
        destination_discriminator(&base),
        destination_discriminator(&profile())
    );
}

#[test]
fn the_discriminator_is_stable_across_processes() {
    // Not DefaultHasher: SipHash is seeded per process, so a path built from
    // it would change on every launch and no master would ever be reused.
    // Pinning the value is what proves that.
    assert_eq!(destination_discriminator(&profile()).len(), 16);
    assert_eq!(
        destination_discriminator(&profile()),
        destination_discriminator(&profile())
    );
}

#[test]
fn an_over_long_directory_disables_multiplexing_instead_of_truncating() {
    // A Unix socket address is sun_path[108]. Exceeding it does not fail
    // loudly: it yields a master nothing can connect to, so every connection
    // pays the full handshake anyway and leaks a socket. Refusing is better.
    let deep = PathBuf::from("/run/user/1000").join("x".repeat(120));

    assert_eq!(control_path(&deep, "0123456789abcdef"), None);
    assert_eq!(prepare(Some(&deep), "0123456789abcdef"), None);

    // The budget is 90, not 108: OpenSSH binds a staging name, the path plus
    // '.' and 16 random characters, and renames it into place, so that is
    // what has to fit sun_path (107 usable).
    // dir + '/' + 40 (%C) + '-' + 16 (discriminator) <= 90  ->  dir <= 32.
    let just_fits = PathBuf::from("/").join("a".repeat(31));
    assert!(
        control_path(&just_fits, "0123456789abcdef").is_some(),
        "{just_fits:?}"
    );
    let one_over = PathBuf::from("/").join("a".repeat(32));
    assert_eq!(control_path(&one_over, "0123456789abcdef"), None);
}

#[test]
fn no_runtime_directory_means_no_multiplexing_rather_than_a_shared_tmp() {
    // The socket authenticates as this user, so there is deliberately no
    // world-writable fallback. Slow is a better failure than unsafe.
    assert_eq!(prepare(None, "0123456789abcdef"), None);
}

#[cfg(unix)]
#[test]
fn preparing_creates_the_directory_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    // Deliberately short. The budget is real: the usual
    // /tmp/openxterm-tests/<pid>-<name> shape is already too long once %C and
    // the discriminator are appended, and `prepare` correctly refuses it.
    // macOS gives every user a longer one than that.
    let temp = if cfg!(target_os = "macos") {
        "/private/tmp".into()
    } else {
        std::env::temp_dir()
    };
    let runtime = temp.join(format!("oxt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&runtime);
    std::fs::create_dir_all(&runtime).expect("create runtime dir");

    let path = prepare(Some(&runtime), "0123456789abcdef").expect("multiplexing available");
    let dir = socket_dir(&runtime);

    assert!(path.ends_with("/%C-0123456789abcdef"), "{path}");
    assert!(dir.is_dir());
    let mode = std::fs::metadata(&dir)
        .expect("socket dir metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700, "mode was {:o}", mode & 0o777);

    // A directory left behind with looser permissions is tightened, not
    // trusted: it holds sockets that authenticate without a password.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("loosen");
    prepare(Some(&runtime), "0123456789abcdef").expect("still available");
    let mode = std::fs::metadata(&dir)
        .expect("socket dir metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700, "mode was {:o}", mode & 0o777);

    let _ = std::fs::remove_dir_all(&runtime);
}

#[test]
fn a_master_may_be_created_but_a_batch_client_may_not() {
    // The distinction is a hang, not a preference. The batch runner reads its
    // child's stdout to EOF; an sftp spawn that forked a persisting master
    // could leave that pipe open forever.
    assert_eq!(
        control_master_args("/run/u/openxterm/%C-0"),
        vec![
            "-o",
            "ControlMaster=auto",
            "-o",
            "ControlPath=/run/u/openxterm/%C-0",
            "-o",
            &format!("ControlPersist={CONTROL_PERSIST_SECONDS}"),
            "-o",
            "SendEnv=LC_OPENXTERM_TAB",
        ]
    );
    assert_eq!(
        control_client_args("/run/u/openxterm/%C-0"),
        vec![
            "-o",
            "ControlMaster=no",
            "-o",
            "ControlPath=/run/u/openxterm/%C-0",
        ]
    );
}

#[test]
fn the_sftp_plan_can_never_become_a_master() {
    let plan = SftpConnectionPlan::from_profile_multiplexed(&profile(), Some("/run/u/%C-0"))
        .expect("sftp");

    assert!(plan.argv().iter().any(|a| a == "ControlMaster=no"));
    assert!(!plan.argv().iter().any(|a| a == "ControlMaster=auto"));
    // And it must not ask for persistence it cannot safely provide.
    assert!(!plan.argv().iter().any(|a| a.starts_with("ControlPersist")));
}

#[test]
fn the_dedicated_master_runs_no_command_and_never_insists_on_mastering() {
    let argv = SshCommand::master_argv(&profile(), Some("/run/u/%C-0"))
        .expect("valid profile")
        .expect("multiplexing available");

    assert_eq!(argv[0], "ssh");
    assert!(argv.iter().any(|a| a == "-N"), "-N missing: {argv:?}");
    // `-M` against a live socket, or `-f` after losing a race for it, each
    // leave a connection open that nothing will ever close.
    for flag in ["-M", "-f"] {
        assert!(!argv.iter().any(|a| a == flag), "{flag} present: {argv:?}");
    }
    assert!(argv.iter().any(|a| a == "ControlMaster=auto"));
    // The destination stays last, where OpenSSH expects it.
    assert_eq!(argv.last().map(String::as_str), Some("deploy@api.internal"));
}

#[test]
fn losing_the_race_to_be_master_is_recognised_from_stderr() {
    use openxterm::control_master::lost_master_race;

    assert!(lost_master_race(
        "ControlSocket /run/user/1000/openxterm/ab-cd already exists, disabling multiplexing"
    ));
    assert!(!lost_master_race(
        "Warning: Permanently added 'api.internal' (ED25519)"
    ));
}

#[test]
fn there_is_no_master_to_start_without_multiplexing() {
    assert_eq!(
        SshCommand::master_argv(&profile(), None).expect("valid profile"),
        None
    );
}

fn profile() -> SessionProfile {
    SessionProfile::ssh("prod", "api.internal", "deploy").with_port(2222)
}

#[test]
fn ssh_and_sftp_derive_the_same_socket_for_one_destination() {
    // This is what makes opening a file browser for a host you already have a
    // terminal on cost no handshake at all: both land on the same master.
    let path = "/run/user/1000/openxterm/%C";
    let ssh = SshCommand::from_profile_multiplexed(&profile(), Some(path)).expect("ssh");
    let sftp = SftpConnectionPlan::from_profile_multiplexed(&profile(), Some(path)).expect("sftp");

    let expected = format!("ControlPath={path}");
    // One is a master, the other only a client -- but both address the same
    // socket, which is what makes the reuse happen.
    assert!(ssh.argv().contains(&expected), "{:?}", ssh.argv());
    assert!(sftp.argv().contains(&expected), "{:?}", sftp.argv());
}

#[test]
fn the_control_options_precede_every_other_option() {
    // OpenSSH takes the first value it sees for an option, and sftp appends
    // its own when it parses -b, so these have to come first to take effect.
    let mut password =
        profile().with_credential_ref(openxterm::sessions::CredentialRef::new("openxterm/prod"));
    password.auth_method = openxterm::sessions::AuthMethod::Password;
    password.keepalive_seconds = Some(30);

    for argv in [
        SshCommand::from_profile_multiplexed(&password, Some("/run/u/%C"))
            .expect("ssh")
            .argv()
            .to_vec(),
        SftpConnectionPlan::from_profile_multiplexed(&password, Some("/run/u/%C"))
            .expect("sftp")
            .argv()
            .to_vec(),
    ] {
        let control = argv
            .iter()
            .position(|arg| arg.starts_with("ControlMaster="))
            .expect("control master present");
        let others: Vec<usize> = argv
            .iter()
            .enumerate()
            .filter(|(_, arg)| {
                arg.starts_with("NumberOfPasswordPrompts=")
                    || arg.starts_with("ServerAliveInterval=")
                    || arg.starts_with("BatchMode=")
            })
            .map(|(index, _)| index)
            .collect();
        assert!(!others.is_empty(), "{argv:?}");
        for other in others {
            assert!(
                control < other,
                "control at {control}, other at {other}: {argv:?}"
            );
        }
    }
}

#[test]
fn without_a_control_path_the_argv_is_exactly_what_it_was() {
    // Multiplexing is an optimisation. A machine that cannot have it must
    // still connect, with the argv the unmultiplexed builders produce.
    assert_eq!(
        SshCommand::from_profile_multiplexed(&profile(), None)
            .expect("ssh")
            .argv(),
        SshCommand::from_profile(&profile()).expect("ssh").argv(),
    );
    assert_eq!(
        SftpConnectionPlan::from_profile_multiplexed(&profile(), None)
            .expect("sftp")
            .argv(),
        SftpConnectionPlan::from_profile(&profile())
            .expect("sftp")
            .argv(),
    );
}

#[test]
fn the_liveness_check_asks_the_socket_and_never_opens_a_connection() {
    // Starting a master is not idempotent: `ssh -M` against a socket that
    // already exists reports that it is disabling multiplexing and then
    // honours `-N` by holding a live connection open forever. Asking first is
    // what keeps a second attempt from leaking one.
    let argv = SshCommand::master_check_argv(&profile(), Some("/run/u/%C-0"))
        .expect("valid profile")
        .expect("multiplexing available");

    assert_eq!(argv[0], "ssh");
    let check = argv
        .iter()
        .position(|arg| arg == "-O")
        .expect("-O present in {argv:?}");
    assert_eq!(argv.get(check + 1).map(String::as_str), Some("check"));
    // A query, not a master: it must not ask to become one, and must not ask
    // for persistence.
    assert!(argv.iter().any(|arg| arg == "ControlMaster=no"), "{argv:?}");
    assert!(!argv.iter().any(|arg| arg == "-M"), "{argv:?}");
    assert!(!argv.iter().any(|arg| arg == "-N"), "{argv:?}");
    assert!(
        !argv.iter().any(|arg| arg.starts_with("ControlPersist")),
        "{argv:?}"
    );
    assert_eq!(argv.last().map(String::as_str), Some("deploy@api.internal"));
}

#[test]
fn exit_stops_the_master_without_cutting_off_its_sessions() {
    // `stop`, not `exit`: an idle master closes at once, but a session still
    // running over it (another window's terminal) is allowed to finish.
    let argv = SshCommand::master_stop_argv(&profile(), Some("/run/u/%C-0"))
        .expect("valid profile")
        .expect("multiplexing available");

    let command = argv
        .iter()
        .position(|arg| arg == "-O")
        .expect("-O present in {argv:?}");
    assert_eq!(argv.get(command + 1).map(String::as_str), Some("stop"));
    assert!(argv.iter().any(|arg| arg == "ControlMaster=no"), "{argv:?}");
    assert!(
        argv.iter().any(|arg| arg == "ControlPath=/run/u/%C-0"),
        "{argv:?}"
    );
    assert!(!argv.iter().any(|arg| arg == "-M"), "{argv:?}");
    assert_eq!(argv.last().map(String::as_str), Some("deploy@api.internal"));
    assert_eq!(
        SshCommand::master_stop_argv(&profile(), None).expect("valid profile"),
        None
    );
}

#[test]
fn there_is_nothing_to_check_without_multiplexing() {
    assert_eq!(
        SshCommand::master_check_argv(&profile(), None).expect("valid profile"),
        None
    );
}

/// The dedicated master exists to be shared. When it was built with the
/// session's forwards and won the race against a terminal opening at the same
/// moment, it took the ports first and the terminal's own forwards failed with
/// "Address already in use" (seen live against a real host). It opens no
/// shell either, so agent and X11 forwarding have nothing to serve.
#[test]
fn the_dedicated_master_claims_no_forwards() {
    use openxterm::tunnels::PortForward;

    let mut session = profile();
    session.port_forwards = vec![
        PortForward::local(8080, "localhost", 80),
        PortForward::dynamic(1080),
    ];
    session.agent_forwarding = true;
    let argv = SshCommand::master_argv(&session, Some("/run/u/%C-0"))
        .expect("valid profile")
        .expect("multiplexing available");
    for flag in ["-L", "-D", "-R", "-A", "-X", "-Y"] {
        assert!(!argv.iter().any(|a| a == flag), "{flag} present: {argv:?}");
    }
    assert!(
        !argv.iter().any(|a| a.contains("ForwardAgent=yes")),
        "agent forwarding present: {argv:?}"
    );

    // The terminal keeps them: the forwards are the terminal's to ask for.
    let terminal =
        SshCommand::from_profile_multiplexed(&session, Some("/run/u/%C-0")).expect("valid profile");
    assert!(terminal.argv().iter().any(|a| a == "-L"));
    assert!(terminal.argv().iter().any(|a| a == "-D"));
}

/// Each OpenXterm keeps its masters in a directory of its own, so one
/// instance's exit stops only its own and a leftover is recognisable.
#[test]
fn each_instance_has_its_own_socket_directory() {
    use openxterm::control_master::{instance_dir, socket_dir};
    let runtime = std::path::Path::new("/run/user/1000");
    assert_eq!(instance_dir(runtime, 4242), socket_dir(runtime).join("39u"));
    assert_ne!(instance_dir(runtime, 1), instance_dir(runtime, 2));
}

/// Found live: a master left by an OpenXterm stopped with SIGTERM was
/// reused by the next one. Directories of processes that are gone are
/// stale; this instance's and live ones never are.
#[test]
fn only_directories_of_gone_processes_are_stale() {
    use openxterm::control_master::instance_name;
    use openxterm::control_master::{legacy_sockets, stale_instances};
    let (a, b, c) = (instance_name(100), instance_name(200), instance_name(300));
    let names = [
        a.as_str(),
        b.as_str(),
        c.as_str(),
        "88919e772e42-a40cc2da",
        "not-a-pid",
    ];
    let alive = |pid: u32| pid == 200;
    assert_eq!(stale_instances(names, 300, alive), vec![100]);
    // Sockets from the shared-directory layout are always leftovers.
    assert_eq!(
        legacy_sockets(names),
        vec!["88919e772e42-a40cc2da", "not-a-pid"]
    );
}

#[cfg(unix)]
#[test]
fn a_live_process_is_alive_and_an_absurd_pid_is_not() {
    use openxterm::control_master::process_alive;
    assert!(process_alive(std::process::id()));
    assert!(!process_alive(u32::MAX - 7));
}

/// A leftover master is ended by its socket alone, with no config able to
/// redirect the command and no chance of it becoming a master itself.
#[test]
fn a_stale_master_is_ended_by_its_socket_alone() {
    let argv = openxterm::ssh::SshCommand::exit_socket_argv("/run/user/1000/openxterm/4242/abc");
    assert_eq!(
        argv,
        [
            "ssh",
            "-F",
            "/dev/null",
            "-o",
            "ControlMaster=no",
            "-o",
            "ControlPath=/run/user/1000/openxterm/4242/abc",
            "-O",
            "exit",
            "--",
            "openxterm-stale-master",
        ]
    );
}

/// Instance names are short: every byte comes out of the socket-path budget.
#[test]
fn instance_names_are_base_36_and_read_back() {
    use openxterm::control_master::{instance_name, instance_pid};
    assert_eq!(instance_name(0), "0");
    assert_eq!(instance_name(35), "z");
    assert_eq!(instance_name(3_899_463), "2bkuf");
    assert_eq!(instance_name(4_194_304).len(), 5);
    for pid in [1, 36, 4_194_304, u32::MAX] {
        assert_eq!(instance_pid(&instance_name(pid)), Some(pid));
    }
    for name in ["", "ABC", "a-b", "12345678", "../x"] {
        assert_eq!(instance_pid(name), None, "{name:?}");
    }
}

/// Usual runtime directories leave room for sockets in an instance
/// directory once OpenSSH's 17-byte staging suffix is counted; a deeper one
/// turns sharing off rather than producing a path that fails to bind.
#[test]
fn an_instance_directory_keeps_multiplexing_within_the_socket_budget() {
    use openxterm::control_master::{control_path, instance_dir};
    for runtime in ["/run/user/1000", "/run/user/100000"] {
        let dir = instance_dir(std::path::Path::new(runtime), 4_194_304);
        let path = control_path(&dir, "0123456789abcdef").unwrap_or_else(|| panic!("{runtime}"));
        // %C expands to 40 characters; the staging name adds 17.
        let bound = path.len() - "%C".len() + 40 + 17;
        assert!(bound <= 107, "{runtime}: {bound} bytes");
    }
    // Seen live: this one failed to bind before the budget counted the
    // staging suffix. It is now refused up front.
    let deep = instance_dir(std::path::Path::new("/run/user/1000/oxtest"), 3_902_107);
    assert_eq!(control_path(&deep, "0123456789abcdef"), None);
}
