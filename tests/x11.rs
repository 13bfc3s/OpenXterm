use openxterm::x11::{DesktopSession, RemoteGuiWorkflow, X11Diagnostic};

#[test]
fn x11_diagnostics_identify_missing_display_and_xauthority_context() {
    let diagnostics = X11Diagnostic::inspect(None, None, DesktopSession::Wayland);

    assert!(diagnostics.requires_attention());
    assert_eq!(
        diagnostics.messages(),
        &[
            "DISPLAY is not set; X11 forwarding cannot launch remote GUI apps.",
            "XAUTHORITY is not set; xauth cookies may be unavailable for forwarded apps.",
            "Wayland sessions may require XWayland, waypipe, xpra, VNC, or RDP helpers for reliable remote GUI workflows.",
        ]
    );
}

#[test]
fn remote_gui_workflow_documents_wayland_limitations_and_helper_tools() {
    let workflow = RemoteGuiWorkflow::wayland_guidance();

    assert!(workflow.summary().contains("Wayland"));
    assert_eq!(
        workflow.helper_tools(),
        &["XWayland", "waypipe", "xpra", "VNC", "RDP"]
    );
    assert!(workflow
        .ui_notes()
        .contains("does not embed a Windows-style X server"));
}

#[test]
fn classify_display_distinguishes_local_forwarded_and_direct_remote() {
    use openxterm::x11::{classify_display, DisplayKind};

    assert_eq!(classify_display(None), DisplayKind::Unset);
    assert_eq!(classify_display(Some("  ")), DisplayKind::Unset);
    assert_eq!(classify_display(Some(":0")), DisplayKind::Local);
    assert_eq!(classify_display(Some(":0.0")), DisplayKind::Local);
    // ssh -X allocates loopback displays at offset >= 10.
    assert_eq!(
        classify_display(Some("localhost:10.0")),
        DisplayKind::SshForwarded
    );
    assert_eq!(
        classify_display(Some("127.0.0.1:11")),
        DisplayKind::SshForwarded
    );
    // A loopback display below the offset is a local TCP display.
    assert_eq!(classify_display(Some("localhost:0")), DisplayKind::Local);
    // A non-loopback host is a direct (insecure) remote X connection.
    assert_eq!(
        classify_display(Some("192.168.1.5:0")),
        DisplayKind::DirectRemote
    );
    assert_eq!(
        classify_display(Some("not-a-display")),
        DisplayKind::Malformed
    );
}

#[test]
fn xauth_cookie_lookup_matches_the_display_number() {
    use openxterm::x11::{display_number, xauth_has_cookie_for};

    let output = "\
myhost/unix:10  MIT-MAGIC-COOKIE-1  0123abcd
#ffff0100/unix:11  MIT-MAGIC-COOKIE-1  4567ef01
";
    assert_eq!(display_number("localhost:10.0"), Some(10));
    assert!(xauth_has_cookie_for(output, 10));
    assert!(xauth_has_cookie_for(output, 11));
    // No cookie for a display that is not listed.
    assert!(!xauth_has_cookie_for(output, 12));
    assert!(!xauth_has_cookie_for("", 10));
}

#[test]
fn analyze_display_flags_missing_forwarding_cookie() {
    use openxterm::x11::{DesktopSession, DisplayDiagnostics, DisplayKind, FindingLevel};

    // Forwarded display but no matching cookie -> a warning.
    let diag = DisplayDiagnostics::analyze(
        Some("localhost:10.0"),
        Some("/home/alice/.Xauthority"),
        DesktopSession::X11,
        Some("myhost/unix:11  MIT-MAGIC-COOKIE-1  dead"),
    );
    assert_eq!(diag.display_kind, DisplayKind::SshForwarded);
    assert!(diag.has_warnings());
    assert!(diag
        .findings
        .iter()
        .any(|f| f.level == FindingLevel::Warn && f.message.contains("No xauth cookie")));

    // Present cookie -> ok, no warnings.
    let ok = DisplayDiagnostics::analyze(
        Some("localhost:10.0"),
        Some("/home/alice/.Xauthority"),
        DesktopSession::X11,
        Some("myhost/unix:10  MIT-MAGIC-COOKIE-1  beef"),
    );
    assert!(!ok.has_warnings());

    // Unset display -> warning, and no cookie checks attempted.
    let unset = DisplayDiagnostics::analyze(None, None, DesktopSession::Unknown, None);
    assert!(unset.has_warnings());
    assert_eq!(unset.display_kind, DisplayKind::Unset);

    // Direct remote display over TCP -> insecure warning.
    let remote = DisplayDiagnostics::analyze(Some("10.0.0.9:0"), None, DesktopSession::X11, None);
    assert!(remote
        .findings
        .iter()
        .any(|f| f.level == FindingLevel::Warn && f.message.contains("insecure")));
}
