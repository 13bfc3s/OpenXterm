use std::net::IpAddr;
use std::time::Duration;

use openxterm::controllers::port_forwards::{
    exposure_warning, format_forward_lines, forward_status, parse_forward_lines, probe_address,
    reach, Carrier, ForwardStatus, Reach, SETTLE,
};
use openxterm::tunnels::{PortForward, PortForwardKind};

fn one(line: &str) -> PortForward {
    let mut forwards = parse_forward_lines(line).expect("valid forward");
    assert_eq!(forwards.len(), 1);
    forwards.remove(0)
}

#[test]
fn forward_lines_parse_and_format_round_trip() {
    let text = "local 8080 db.internal 5432\nremote 9090 web.internal 80\ndynamic 1080";
    let forwards = parse_forward_lines(text).expect("valid forwards");
    assert_eq!(forwards.len(), 3);
    assert_eq!(format_forward_lines(&forwards), text);

    // Blank lines and short aliases are accepted.
    let forwards = parse_forward_lines("\n  l 1234 h 80  \n\nd 1080\n").expect("aliases");
    assert_eq!(forwards.len(), 2);

    assert!(parse_forward_lines("local 8080 db.internal").is_err());
    assert!(parse_forward_lines("bogus 1 2 3").is_err());
    assert!(parse_forward_lines("local notaport h 80").is_err());
    assert!(parse_forward_lines("local 0 h 80").is_err());
}

#[test]
fn a_bind_address_is_written_and_read_back_instead_of_being_dropped() {
    let text = "local 0.0.0.0:8080 db 5432\nremote 192.168.1.5:9090 web 80\ndynamic [::1]:1080";
    let forwards = parse_forward_lines(text).expect("valid forwards");
    assert_eq!(forwards[0].bind_host(), "0.0.0.0");
    assert_eq!(forwards[1].bind_host(), "192.168.1.5");
    assert_eq!(forwards[2].bind_host(), "::1");
    assert_eq!(forwards[2].kind(), PortForwardKind::Dynamic);
    assert_eq!(format_forward_lines(&forwards), text);

    // Saved forwards that never went through the editor keep theirs too.
    let saved = PortForward::new(PortForwardKind::Local, "*", 8080, "db", 5432);
    assert_eq!(format_forward_lines(&[saved]), "local *:8080 db 5432");
}

#[test]
fn a_bind_address_must_be_unambiguous() {
    assert!(parse_forward_lines("local ::1:8080 db 5432").is_err());
    assert!(parse_forward_lines("local :8080 db 5432").is_err());
    assert!(parse_forward_lines("dynamic []:1080").is_err());
    assert!(parse_forward_lines("local [::1]8080 db 5432").is_err());
}

#[test]
fn only_a_loopback_bind_keeps_a_forward_to_this_machine() {
    assert_eq!(reach(&one("local 8080 db 5432")), Reach::Loopback);
    assert_eq!(reach(&one("local localhost:8080 db 5432")), Reach::Loopback);
    assert_eq!(reach(&one("local 127.0.0.2:8080 db 5432")), Reach::Loopback);
    assert_eq!(reach(&one("dynamic [::1]:1080")), Reach::Loopback);
    assert_eq!(
        reach(&one("local 0.0.0.0:8080 db 5432")),
        Reach::AllInterfaces
    );
    assert_eq!(reach(&one("local *:8080 db 5432")), Reach::AllInterfaces);
    assert_eq!(reach(&one("dynamic [::]:1080")), Reach::AllInterfaces);
    assert_eq!(
        reach(&one("local 192.168.1.5:8080 db 5432")),
        Reach::Address("192.168.1.5".into())
    );
}

#[test]
fn exposed_forwards_say_who_can_use_them_and_through_what() {
    assert_eq!(exposure_warning(&one("local 8080 db 5432"), "prod"), None);

    let local = exposure_warning(&one("local 0.0.0.0:8080 db 5432"), "prod").unwrap();
    assert!(local.contains("every network address"), "{local}");
    assert!(local.contains("db:5432 through prod"), "{local}");

    let proxy = exposure_warning(&one("dynamic 10.0.0.2:1080"), "prod").unwrap();
    assert!(
        proxy.contains("10.0.0.2") && proxy.contains("proxy"),
        "{proxy}"
    );

    let remote = exposure_warning(&one("remote *:9090 web 80"), "prod").unwrap();
    assert!(remote.contains("GatewayPorts"), "{remote}");
}

#[test]
fn a_listener_is_looked_for_where_the_forward_binds() {
    let loopback: IpAddr = "127.0.0.1".parse().unwrap();
    assert_eq!(probe_address(&one("local 8080 db 5432")), Some(loopback));
    assert_eq!(probe_address(&one("local *:8080 db 5432")), Some(loopback));
    assert_eq!(
        probe_address(&one("dynamic [::]:1080")),
        Some("::1".parse().unwrap())
    );
    assert_eq!(
        probe_address(&one("local 192.168.1.5:8080 db 5432")),
        Some("192.168.1.5".parse().unwrap())
    );
    assert_eq!(probe_address(&one("local gateway.lan:8080 db 5432")), None);
}

#[test]
fn a_new_tunnel_does_not_claim_a_listener_that_may_be_someone_elses() {
    let forward = one("local 8080 db 5432");
    assert_eq!(
        forward_status(&forward, Carrier::Tunnel(SETTLE / 2), Some(true)),
        ForwardStatus::Connecting
    );
    assert_eq!(
        forward_status(&forward, Carrier::Tunnel(SETTLE), Some(true)),
        ForwardStatus::Listening("127.0.0.1:8080".into())
    );
    assert_eq!(
        forward_status(&forward, Carrier::Terminal, Some(false)),
        ForwardStatus::NoListener("127.0.0.1:8080".into())
    );
    assert_eq!(
        forward_status(&forward, Carrier::Exited, Some(true)),
        ForwardStatus::Down
    );
}

/// A wildcard bind is probed on loopback (the only address a connection test
/// can reach for it), but its status line names where it really listens:
/// seen live, "listening on 127.0.0.1:28090" sat under a socket bound to
/// 0.0.0.0, beside the warning that other computers can use it.
#[test]
fn a_wildcard_forward_says_it_listens_everywhere_not_on_loopback() {
    let settled = Carrier::Tunnel(SETTLE);
    assert_eq!(
        forward_status(&one("local 0.0.0.0:28090 db 5432"), settled, Some(true)),
        ForwardStatus::Listening("0.0.0.0:28090".into())
    );
    assert_eq!(
        forward_status(&one("dynamic [::]:1080"), settled, Some(true)),
        ForwardStatus::Listening("[::]:1080".into())
    );
    assert_eq!(
        forward_status(&one("local *:8080 db 5432"), settled, Some(false)),
        ForwardStatus::NoListener("every address, port 8080".into())
    );
    // A named address and loopback read as they always did.
    assert_eq!(
        forward_status(&one("local 192.168.1.5:8080 db 5432"), settled, Some(true)),
        ForwardStatus::Listening("192.168.1.5:8080".into())
    );
}

#[test]
fn a_remote_forward_is_confirmed_only_by_a_tunnel_that_stays_up() {
    let forward = one("remote 9090 web 80");
    assert_eq!(
        forward_status(&forward, Carrier::Tunnel(Duration::from_secs(60)), None),
        ForwardStatus::AcceptedByServer
    );
    assert_eq!(
        forward_status(&forward, Carrier::Terminal, None),
        ForwardStatus::Requested
    );
}

#[test]
fn a_forward_bound_to_a_host_name_is_not_probed() {
    let forward = one("local gateway.lan:8080 db 5432");
    assert_eq!(
        forward_status(&forward, Carrier::Terminal, None),
        ForwardStatus::Unchecked
    );
    assert_eq!(
        forward_status(&forward, Carrier::Terminal, Some(true)),
        ForwardStatus::Unchecked
    );
}

#[test]
fn a_forward_added_after_the_tunnel_started_is_not_carried_by_it() {
    use openxterm::controllers::port_forwards::carried_by;
    let argv: Vec<String> = ["ssh", "-L", "127.0.0.1:8080:db:5432", "-N", "host"]
        .map(String::from)
        .to_vec();
    assert!(carried_by(&argv, &one("local 8080 db 5432")));
    assert!(!carried_by(&argv, &one("local 8081 db 5432")));
    // The same spec under another flag is a different forward.
    assert!(!carried_by(&argv, &one("remote 8080 db 5432")));
}
