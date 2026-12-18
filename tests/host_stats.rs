use openxterm::host_stats::{
    format_bytes, format_uptime, local_stats_command, parse_stats, stats_command, stats_plan,
    StatsTarget, STATS_SCRIPT,
};
use openxterm::sessions::{AuthMethod, SessionProfile};
use openxterm::ssh::SshCommand;
use openxterm::workspace_state::TabOrigin;

const SAMPLE: &str = "\
host web01
uptime_s 90061
proc 142
fds 1184
users 3
clients 7
mem_total_kb 16000000
mem_avail_kb 8000000
disk_root 50000000000 100000000000
nfs 2
cpu_samples 1000 800 1100 850
net_samples 1000 2000 4000 8000
";

#[test]
fn parses_a_full_stats_sample() {
    let stats = parse_stats(SAMPLE);
    assert_eq!(stats.host.as_deref(), Some("web01"));
    assert_eq!(stats.uptime.as_deref(), Some("1d 1h 1m"));
    assert_eq!(stats.processes.as_deref(), Some("142"));
    assert_eq!(stats.fds.as_deref(), Some("1184"));
    assert_eq!(stats.users.as_deref(), Some("3"));
    assert_eq!(stats.clients.as_deref(), Some("7"));
    assert_eq!(stats.nfs.as_deref(), Some("2"));
    // 8M of 16M kB used -> 50%.
    assert_eq!(stats.cpu.as_deref(), Some("50%"));
    assert!(
        stats.ram.as_deref().unwrap().contains("50%"),
        "{:?}",
        stats.ram
    );
    assert!(
        stats.disk.as_deref().unwrap().contains("50%"),
        "{:?}",
        stats.disk
    );
    // Rates over the 0.3s window, formatted as bytes/second.
    assert!(stats.net_up.as_deref().unwrap().ends_with("/s"));
    assert!(stats.net_down.as_deref().unwrap().ends_with("/s"));
}

#[test]
fn missing_or_malformed_fields_stay_none() {
    let stats = parse_stats("host \nproc \ncpu_samples 1 2\n");
    assert_eq!(stats.host, None); // empty value
    assert_eq!(stats.processes, None);
    assert_eq!(stats.cpu, None); // needs four numbers
    assert_eq!(stats.ram, None);
    assert_eq!(stats.net_up, None);
}

#[test]
fn cpu_handles_zero_delta() {
    // Identical samples -> no elapsed jiffies -> 0%.
    let stats = parse_stats("cpu_samples 500 300 500 300\n");
    assert_eq!(stats.cpu.as_deref(), Some("0%"));
}

#[test]
fn format_helpers_are_human_readable() {
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1024), "1.0 KiB");
    assert_eq!(format_bytes(1024 * 1024), "1.0 MiB");
    assert_eq!(format_uptime(59), "0m");
    assert_eq!(format_uptime(3_661), "1h 1m");
    assert_eq!(format_uptime(90_061), "1d 1h 1m");
}

#[test]
fn stats_command_is_non_interactive_and_reuses_session_params() {
    let profile = SessionProfile::ssh("prod", "web.example.com", "deploy").with_port(2222);
    let base = SshCommand::from_profile(&profile).expect("build ssh command");
    let (program, args) = stats_command(&base);

    assert_eq!(program, "ssh");
    // Non-interactive options are present so the poll can never prompt/hang.
    assert!(args.iter().any(|a| a == "BatchMode=yes"));
    assert!(args.iter().any(|a| a == "ConnectTimeout=5"));
    // The session's own port is preserved.
    let port_pos = args.iter().position(|a| a == "-p").expect("port flag");
    assert_eq!(args[port_pos + 1], "2222");
    // The remote command is last, and the host immediately precedes it.
    assert_eq!(args.last().map(String::as_str), Some(STATS_SCRIPT));
    assert_eq!(args[args.len() - 2], "deploy@web.example.com");
    // Options must come before the host (ssh ignores them otherwise).
    let host_pos = args.len() - 2;
    let batch_pos = args.iter().position(|a| a == "BatchMode=yes").unwrap();
    assert!(batch_pos < host_pos);
}

#[test]
fn the_local_command_runs_the_same_script_without_a_network() {
    let (program, args) = local_stats_command();

    // A fixed argv: nothing is interpolated into it and no part comes from
    // user input, so there is no injection surface to escape.
    assert_eq!(program, "sh");
    assert_eq!(args, vec!["-c".to_string(), STATS_SCRIPT.to_string()]);

    // The *same* script the remote form sends, not a second copy that could
    // drift from it — which is what makes the two paths report like for like.
    let profile = SessionProfile::ssh("prod", "web.example.com", "deploy");
    let base = SshCommand::from_profile(&profile).expect("build ssh command");
    let (_, remote_args) = stats_command(&base);
    assert_eq!(remote_args.last().map(String::as_str), Some(STATS_SCRIPT));

    // And nothing about ssh leaks into the local form.
    assert!(!args.iter().any(|arg| arg.contains("BatchMode")));
    assert!(!args.iter().any(|arg| arg.contains('@')));
}

#[test]
fn a_local_pane_is_polled_locally_and_needs_no_credentials() {
    let origin = TabOrigin::Local { profile: None };
    let plan = stats_plan(Some(&origin), None, true).expect("a local pane has a host to report on");

    assert_eq!(plan.target, StatsTarget::Local);
    // No session, no credentials, nothing that can refuse: always pollable.
    assert!(plan.pollable);
    assert_eq!(plan.target.session(), None);
    // The auth method of some unrelated session must not change this.
    let with_auth =
        stats_plan(Some(&origin), Some(AuthMethod::Password), true).expect("still local");
    assert_eq!(with_auth, plan);
}

#[test]
fn a_remote_session_is_pollable_unless_it_needs_a_password() {
    for (auth, pollable) in [
        (AuthMethod::Agent, true),
        (AuthMethod::IdentityFile, true),
        // The stats connection is deliberately non-interactive, so it cannot
        // answer a prompt; polling would fail every interval, invisibly.
        (AuthMethod::Password, false),
    ] {
        let origin = TabOrigin::Session {
            name: "prod".to_string(),
        };
        let plan =
            stats_plan(Some(&origin), Some(auth.clone()), true).expect("a session has a host");
        assert_eq!(plan.target, StatsTarget::Remote("prod".to_string()));
        assert_eq!(plan.target.session(), Some("prod"));
        assert_eq!(plan.pollable, pollable, "{auth:?}");
    }

    // An SFTP pane reports on the same host as its session.
    let sftp = TabOrigin::Sftp {
        name: "prod".to_string(),
    };
    let plan =
        stats_plan(Some(&sftp), Some(AuthMethod::Agent), true).expect("an sftp pane has a host");
    assert_eq!(plan.target, StatsTarget::Remote("prod".to_string()));
}

#[test]
fn a_pane_that_is_not_a_terminal_gets_no_bar() {
    // Home and the SFTP workspace have their own status line and no host to
    // report on, so the bar is absent rather than showing stale numbers.
    assert_eq!(stats_plan(None, None, true), None);
    assert_eq!(stats_plan(None, Some(AuthMethod::Agent), true), None);
}

#[test]
fn the_local_target_cannot_be_confused_with_a_session() {
    // The poller is restarted when its target changes, and that comparison
    // used to be on a session *name*. A typed target is what stops a session
    // named after the local label from being mistaken for the local machine.
    assert_ne!(
        StatsTarget::Local,
        StatsTarget::Remote(openxterm::native_window::LOCAL_HOST_STATS_TITLE.to_string())
    );
    assert_ne!(
        StatsTarget::Remote("a".to_string()),
        StatsTarget::Remote("b".to_string())
    );
}

#[test]
fn an_ended_session_is_not_polled() {
    // Polls ride the session's shared connection. Once the session has ended
    // there is nothing to ride, and each poll would be a fresh sign-in, every
    // few seconds, that nobody asked for (seen live: one login per five
    // seconds in the server's auth log after `exit`).
    let origin = TabOrigin::Session {
        name: "prod".to_string(),
    };
    let ended = stats_plan(Some(&origin), Some(AuthMethod::Agent), false).expect("still a host");
    assert_eq!(ended.target, StatsTarget::Remote("prod".to_string()));
    assert!(!ended.pollable);
    // A local pane has no session to end.
    let local = TabOrigin::Local { profile: None };
    assert!(stats_plan(Some(&local), None, false).unwrap().pollable);
}

#[test]
fn the_remote_probe_rides_the_shared_connection_without_forwards() {
    use openxterm::sessions::SessionProfile;
    use openxterm::tunnels::PortForward;

    let mut profile = SessionProfile::ssh("prod", "api.internal", "deploy");
    profile.port_forwards = vec![
        PortForward::local(8080, "localhost", 80),
        PortForward::dynamic(1080),
    ];
    profile.agent_forwarding = true;
    let base = SshCommand::shared_client(&profile, Some("/run/u/%C-0")).unwrap();
    let (_, args) = stats_command(&base);
    assert!(args.iter().any(|a| a == "ControlMaster=no"), "{args:?}");
    assert!(!args.iter().any(|a| a == "ControlMaster=auto"), "{args:?}");
    for flag in ["-L", "-D", "-R", "-A", "-X", "-Y"] {
        assert!(!args.iter().any(|a| a == flag), "{flag} present: {args:?}");
    }
}
