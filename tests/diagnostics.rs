use openxterm::diagnostics::{AppError, ErrorKind, Redacted, ResultExt};

#[test]
fn error_kinds_cover_security_sensitive_product_layers() {
    let expected = [
        ErrorKind::Authentication,
        ErrorKind::Configuration,
        ErrorKind::FileTransfer,
        ErrorKind::Network,
        ErrorKind::Ssh,
        ErrorKind::Storage,
        ErrorKind::Terminal,
    ];

    assert_eq!(expected.len(), 7);
}

#[test]
fn redacted_values_never_display_their_secret() {
    let secret = Redacted::new("hunter2-token");

    assert_eq!(secret.expose(), "hunter2-token");
    assert_eq!(secret.to_string(), "[REDACTED]");
    assert_eq!(format!("{secret:?}"), "[REDACTED]");
}

#[test]
fn app_error_separates_user_message_from_diagnostic_context() {
    let error = AppError::new(
        ErrorKind::Configuration,
        "Could not load OpenXterm settings",
    )
    .with_diagnostic("config path missing: /home/user/.config/openxterm/config.toml");

    assert_eq!(error.user_message(), "Could not load OpenXterm settings");
    assert_eq!(error.kind(), ErrorKind::Configuration);
    assert!(error.diagnostic().contains("config path missing"));
    assert_eq!(error.to_string(), "Could not load OpenXterm settings");
}

#[test]
fn error_context_redacts_sensitive_values() {
    let password = Redacted::new("ssh-password-123");
    let error = AppError::new(ErrorKind::Authentication, "SSH authentication failed")
        .with_diagnostic(format!("password={password:?}"));

    assert_eq!(error.user_message(), "SSH authentication failed");
    assert!(!error.diagnostic().contains("ssh-password-123"));
    assert!(error.diagnostic().contains("[REDACTED]"));
}

#[test]
fn result_extension_adds_user_safe_context() {
    let result: Result<(), std::io::Error> = Err(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "permission denied",
    ));

    let error = result
        .context(ErrorKind::Storage, "Could not open session database")
        .expect_err("context should convert the error");

    assert_eq!(error.kind(), ErrorKind::Storage);
    assert_eq!(error.user_message(), "Could not open session database");
    assert!(error.diagnostic().contains("permission denied"));
}

#[test]
fn network_diagnostic_plans_use_safe_bounded_commands() {
    use openxterm::diagnostics::{DiagnosticTarget, NetworkDiagnosticPlan};

    let target = DiagnosticTarget::new("example.com").expect("hostname should be valid");

    let ping = NetworkDiagnosticPlan::ping(target.clone(), 4).expect("bounded ping should plan");
    assert_eq!(ping.argv(), &["ping", "-c", "4", "-W", "2", "example.com"]);

    let dns = NetworkDiagnosticPlan::dns_lookup(target.clone()).expect("dns lookup should plan");
    assert_eq!(dns.argv(), &["getent", "ahosts", "example.com"]);

    let trace =
        NetworkDiagnosticPlan::trace_route(target.clone()).expect("trace route should plan");
    assert_eq!(trace.argv(), &["tracepath", "-m", "20", "example.com"]);

    let whois = NetworkDiagnosticPlan::whois(target.clone()).expect("whois should plan");
    assert_eq!(whois.argv(), &["whois", "example.com"]);

    let port = NetworkDiagnosticPlan::tcp_port_check(target, 443).expect("port check should plan");
    assert_eq!(port.argv(), &["nc", "-vz", "-w", "3", "example.com", "443"]);
}

#[test]
fn network_diagnostic_targets_reject_shell_metacharacters_and_port_ranges() {
    use openxterm::diagnostics::{DiagnosticPlanError, DiagnosticTarget, NetworkDiagnosticPlan};

    assert_eq!(
        DiagnosticTarget::new("example.com; rm -rf /").expect_err("metacharacters are unsafe"),
        DiagnosticPlanError::UnsafeTarget
    );
    assert_eq!(
        DiagnosticTarget::new("192.0.2.1-192.0.2.254").expect_err("ranges look like scans"),
        DiagnosticPlanError::UnsafeTarget
    );

    let target = DiagnosticTarget::new("example.com").expect("hostname should be valid");
    assert_eq!(
        NetworkDiagnosticPlan::ping(target.clone(), 11).expect_err("ping count should be bounded"),
        DiagnosticPlanError::UnsafeBound
    );
    assert_eq!(
        NetworkDiagnosticPlan::tcp_port_range_check(target, 22, 25)
            .expect_err("port ranges are stealth scanning adjacent"),
        DiagnosticPlanError::UnsafePortRange
    );
}
