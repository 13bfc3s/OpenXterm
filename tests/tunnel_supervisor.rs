use std::time::{Duration, Instant};

use openxterm::controllers::tunnel_supervisor::{
    TunnelState, TunnelSupervisor, MAX_RETRY_DELAY, STABLE_AFTER,
};

fn at(start: Instant, secs: u64) -> Instant {
    start + Duration::from_secs(secs)
}

#[test]
fn starting_a_tunnel_asks_for_one_spawn() {
    let now = Instant::now();
    let mut tunnels = TunnelSupervisor::default();

    tunnels.start("db");
    assert_eq!(tunnels.due_spawns(now), vec!["db".to_string()]);
    tunnels.spawned("db", now);
    assert_eq!(tunnels.due_spawns(now), Vec::<String>::new(), "only once");
    assert!(matches!(
        tunnels.state("db"),
        Some(TunnelState::Running { .. })
    ));
}

#[test]
fn an_unknown_tunnel_has_no_state() {
    let tunnels = TunnelSupervisor::default();
    assert_eq!(tunnels.state("nope"), None);
}

/// A tunnel that drops is brought back, waiting longer each time it fails
/// quickly so a wrong password or a taken port does not hammer the server.
#[test]
fn a_tunnel_that_keeps_failing_backs_off() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("db");
    tunnels.spawned("db", start);

    tunnels.exited(
        "db",
        Some("bind: Address already in use".into()),
        at(start, 1),
    );
    let first = tunnels.next_retry("db").expect("retry scheduled");
    assert_eq!(first, at(start, 1) + Duration::from_secs(2));
    assert!(tunnels.due_spawns(at(start, 2)).is_empty());
    assert_eq!(tunnels.due_spawns(first), vec!["db".to_string()]);

    tunnels.spawned("db", first);
    tunnels.exited("db", None, first + Duration::from_secs(1));
    let second = tunnels.next_retry("db").expect("retry scheduled");
    assert_eq!(
        second - (first + Duration::from_secs(1)),
        Duration::from_secs(4)
    );

    match tunnels.state("db") {
        Some(TunnelState::Retrying { last_error, .. }) => {
            assert_eq!(
                last_error.as_deref(),
                Some("bind: Address already in use"),
                "the last reason is kept when the next exit gives none"
            );
        }
        other => panic!("expected Retrying, got {other:?}"),
    }
}

#[test]
fn the_retry_delay_is_capped() {
    let mut now = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("db");
    for _ in 0..20 {
        tunnels.spawned("db", now);
        now += Duration::from_millis(500);
        tunnels.exited("db", None, now);
        let retry = tunnels.next_retry("db").expect("retry scheduled");
        assert!(retry - now <= MAX_RETRY_DELAY);
        now = retry;
    }
}

/// A tunnel that stayed up for a while and then dropped is a network blip,
/// not a misconfiguration: it comes back fast, not after the long backoff
/// its earlier failures had built up.
#[test]
fn a_tunnel_that_was_up_for_a_while_reconnects_quickly() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("db");
    for n in 0..4 {
        tunnels.spawned("db", at(start, n * 100));
        tunnels.exited("db", None, at(start, n * 100 + 1));
    }
    let up = at(start, 1000);
    tunnels.spawned("db", up);
    let dropped = up + STABLE_AFTER + Duration::from_secs(5);
    tunnels.exited("db", None, dropped);

    assert_eq!(
        tunnels.next_retry("db"),
        Some(dropped + Duration::from_secs(2))
    );
}

#[test]
fn stopping_a_waiting_tunnel_cancels_its_retry() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("db");
    tunnels.spawned("db", start);
    tunnels.exited("db", None, at(start, 1));

    assert!(!tunnels.stop("db"), "nothing is running to kill");
    assert_eq!(tunnels.state("db"), Some(&TunnelState::Stopped));
    assert!(tunnels.due_spawns(at(start, 600)).is_empty());
}

#[test]
fn stopping_a_running_tunnel_says_to_kill_its_process() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("db");
    tunnels.spawned("db", start);

    assert!(tunnels.stop("db"));
}

/// Exits arriving after the user pressed Stop are the kill they asked for,
/// not a failure to retry.
#[test]
fn an_exit_after_stop_is_not_retried() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("db");
    tunnels.spawned("db", start);
    tunnels.stop("db");

    tunnels.exited("db", None, at(start, 1));

    assert_eq!(tunnels.state("db"), Some(&TunnelState::Stopped));
    assert!(tunnels.due_spawns(at(start, 600)).is_empty());
}

#[test]
fn restarting_a_stopped_tunnel_starts_fresh() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("db");
    for n in 0..5 {
        tunnels.spawned("db", at(start, n * 100));
        tunnels.exited("db", None, at(start, n * 100 + 1));
    }
    tunnels.stop("db");

    tunnels.start("db");
    assert_eq!(tunnels.due_spawns(at(start, 1000)), vec!["db".to_string()]);
    tunnels.spawned("db", at(start, 1000));
    tunnels.exited("db", None, at(start, 1001));
    assert_eq!(
        tunnels.next_retry("db"),
        Some(at(start, 1001) + Duration::from_secs(2)),
        "the old failures do not carry over"
    );
}

#[test]
fn every_running_tunnel_is_listed_for_shutdown() {
    let now = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("a");
    tunnels.start("b");
    tunnels.spawned("a", now);

    assert_eq!(tunnels.running(), vec!["a".to_string()]);
}

#[test]
fn the_earliest_retry_is_reported_for_scheduling_a_frame() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("a");
    tunnels.start("b");
    tunnels.spawned("a", start);
    tunnels.spawned("b", start);
    tunnels.exited("a", None, at(start, 10));
    tunnels.exited("b", None, at(start, 3));

    assert_eq!(
        tunnels.next_deadline(),
        Some(at(start, 3) + Duration::from_secs(2))
    );
}

#[test]
fn status_text_says_what_the_tunnel_is_doing() {
    use openxterm::controllers::tunnel_supervisor::tunnel_status_text;

    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    assert_eq!(tunnel_status_text(tunnels.state("db"), start), "stopped");

    tunnels.start("db");
    assert_eq!(
        tunnel_status_text(tunnels.state("db"), start),
        "starting\u{2026}"
    );

    tunnels.due_spawns(start);
    tunnels.spawned("db", start);
    assert_eq!(
        tunnel_status_text(tunnels.state("db"), at(start, 125)),
        "up 2m"
    );

    tunnels.exited("db", Some("Connection refused".into()), at(start, 130));
    assert_eq!(
        tunnel_status_text(tunnels.state("db"), at(start, 130)),
        "down, retrying in 2s: Connection refused"
    );
}

fn forwarded(name: &str, at_launch: bool) -> openxterm::sessions::SessionProfile {
    openxterm::sessions::SessionProfile {
        name: name.into(),
        host: "db.example.com".into(),
        username: "ops".into(),
        port_forwards: vec![openxterm::tunnels::PortForward::local(
            5432,
            "localhost",
            5432,
        )],
        start_tunnel_at_launch: at_launch,
        ..Default::default()
    }
}

/// MobaSSHTunnel's "Autostart": marked sessions come up with the app, and
/// nothing else does.
#[test]
fn only_marked_sessions_start_their_tunnel_at_launch() {
    use openxterm::controllers::tunnel_supervisor::tunnels_to_start_at_launch;

    let profiles = [forwarded("db", true), forwarded("web", false)];

    assert_eq!(
        tunnels_to_start_at_launch(&profiles),
        vec!["db".to_string()]
    );
}

/// A flag left behind on a session with nothing to forward, or on a kind
/// that has no ssh tunnel, starts nothing.
#[test]
fn a_session_with_no_forwards_or_not_ssh_is_not_started_at_launch() {
    use openxterm::controllers::tunnel_supervisor::tunnels_to_start_at_launch;
    use openxterm::sessions::SessionKind;

    let mut empty = forwarded("empty", true);
    empty.port_forwards.clear();
    let mut telnet = forwarded("telnet", true);
    telnet.kind = SessionKind::Telnet;

    assert!(tunnels_to_start_at_launch(&[empty, telnet]).is_empty());
}

#[test]
fn a_tunnel_failure_names_its_cause_rather_than_ssh_last_complaint() {
    use openxterm::controllers::tunnel_supervisor::ssh_failure_reason;
    let lines = |text: &[&str]| text.iter().map(|line| line.to_string()).collect::<Vec<_>>();

    assert_eq!(
        ssh_failure_reason(&lines(&[
            "bind [127.0.0.1]:18080: Address already in use",
            "channel_setup_fwd_listener_tcpip: cannot listen to port: 18080",
            "Could not request local forwarding.",
        ])),
        Some("port 18080 on this computer is already in use by another program".into())
    );
    assert_eq!(
        ssh_failure_reason(&lines(&[
            "Warning: remote port forwarding failed for listen port 9090",
        ])),
        Some("the server would not listen on port 9090 (in use there, or not allowed)".into())
    );
    assert_eq!(
        ssh_failure_reason(&lines(&["usb@host: Permission denied (publickey)."])),
        Some("the server refused the login: usb@host: Permission denied (publickey).".into())
    );
    assert_eq!(
        ssh_failure_reason(&lines(&[
            "ssh: connect to host example port 22: Connection refused",
            "Could not request local forwarding.",
        ])),
        Some("ssh: connect to host example port 22: Connection refused".into())
    );
    assert_eq!(ssh_failure_reason(&[]), None);
}

/// A tunnel whose session was renamed, deleted or lost its forwards is
/// stopped and forgotten, saying whether a process is left to kill; one
/// whose session is still there is left alone.
#[test]
fn a_tunnel_without_its_session_is_stopped_and_forgotten() {
    let start = Instant::now();
    let mut tunnels = TunnelSupervisor::default();
    tunnels.start("prod");
    tunnels.start("old-name");
    tunnels.start("waiting");
    for name in tunnels.due_spawns(start) {
        if name != "waiting" {
            tunnels.spawned(&name, start);
        } else {
            tunnels.exited(&name, Some("down".into()), start);
        }
    }

    let mut stopped = tunnels.forget_ownerless(&["prod".to_string()]);
    stopped.sort();
    assert_eq!(
        stopped,
        [
            ("old-name".to_string(), true),
            ("waiting".to_string(), false)
        ]
    );
    assert_eq!(tunnels.state("old-name"), None);
    assert_eq!(tunnels.state("waiting"), None);
    assert!(matches!(
        tunnels.state("prod"),
        Some(TunnelState::Running { .. })
    ));
    // Nothing left to retry for the ones that went.
    assert_eq!(tunnels.due_spawns(at(start, 3600)), Vec::<String>::new());
}

/// Exposure is confirmed in Tunneling, by hand; launch has no one to ask. A
/// session marked to start at launch whose forward listens beyond this
/// computer (imported, or edited after it was marked) is held back with the
/// reason, not exposed silently at every start.
#[test]
fn an_exposed_tunnel_is_held_back_at_launch_with_its_reason() {
    use openxterm::controllers::tunnel_supervisor::{
        tunnels_held_back_at_launch, tunnels_to_start_at_launch,
    };

    let mut exposed = forwarded("shared-db", true);
    exposed.port_forwards = vec![openxterm::tunnels::PortForward::new(
        openxterm::tunnels::PortForwardKind::Local,
        "0.0.0.0",
        5432,
        "localhost",
        5432,
    )];
    let mut socks = forwarded("socks", true);
    socks.port_forwards = vec![openxterm::tunnels::PortForward::dynamic_on(
        "192.168.1.10",
        1080,
    )];
    let profiles = [
        forwarded("db", true),
        exposed,
        socks,
        forwarded("off", false),
    ];

    assert_eq!(
        tunnels_to_start_at_launch(&profiles),
        vec!["db".to_string()]
    );
    let held = tunnels_held_back_at_launch(&profiles);
    let names: Vec<&str> = held.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["shared-db", "socks"]);
    assert!(held[0].1.contains("every network address"), "{held:?}");
    assert!(held[1].1.contains("192.168.1.10"), "{held:?}");
}
