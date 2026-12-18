use openxterm::sessions::SessionProfile;
use openxterm::ssh::SshCommand;
use openxterm::tunnels::{PortForward, PortForwardKind, TunnelValidationError};

#[test]
fn ssh_command_includes_local_remote_and_dynamic_forwarding_options() {
    let profile = SessionProfile::ssh("prod", "api.internal", "deploy")
        .with_port_forward(PortForward::local(8080, "127.0.0.1", 80))
        .with_port_forward(PortForward::remote(9000, "localhost", 9001))
        .with_port_forward(PortForward::dynamic(1080));

    let command = SshCommand::from_profile(&profile).expect("profile with tunnels should build");

    assert_eq!(
        command.argv(),
        &[
            "ssh",
            "-p",
            "22",
            "-L",
            "127.0.0.1:8080:127.0.0.1:80",
            "-R",
            "127.0.0.1:9000:localhost:9001",
            "-D",
            "127.0.0.1:1080",
            "--",
            "deploy@api.internal",
        ]
    );
}

#[test]
fn tunnel_validation_rejects_empty_destination_and_zero_ports() {
    let tunnel = PortForward::new(PortForwardKind::Local, "127.0.0.1", 0, " ", 443);

    let errors = tunnel
        .validate()
        .expect_err("invalid tunnel should be rejected");

    assert!(errors.contains(&TunnelValidationError::InvalidBindPort));
    assert!(errors.contains(&TunnelValidationError::MissingDestinationHost));
}

#[test]
fn local_port_probe_detects_listeners_and_refusals() {
    use openxterm::tunnels::port_is_listening;

    // A live listener on an OS-assigned loopback port is detected...
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().expect("local addr").port();
    assert!(port_is_listening(
        std::net::IpAddr::from([127, 0, 0, 1]),
        port
    ));

    // ...and once it is gone, the same port reports no listener.
    drop(listener);
    assert!(!port_is_listening(
        std::net::IpAddr::from([127, 0, 0, 1]),
        port
    ));
}
