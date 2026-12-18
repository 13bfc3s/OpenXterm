use openxterm::controllers::x11_probe::{verdict, X11Verdict};
use openxterm::ssh::{X11_PROBE_DISPLAY, X11_PROBE_XAUTH};

fn answer(display: &str, xauth: &str) -> String {
    format!("Welcome to the server\n{X11_PROBE_DISPLAY}{display}\n{X11_PROBE_XAUTH}{xauth}\n")
}

#[test]
fn the_three_server_outcomes_are_told_apart() {
    let local = Some(":0");
    assert_eq!(
        verdict(local, &answer("localhost:10.0", "yes"), ""),
        X11Verdict::Works("localhost:10.0".into())
    );
    assert_eq!(
        verdict(
            local,
            &answer("", "yes"),
            "X11 forwarding request failed on channel 0\n"
        ),
        X11Verdict::ServerRefuses
    );
    // sshd sets no DISPLAY without xauth either; the missing xauth is the fix.
    assert_eq!(verdict(local, &answer("", "no"), ""), X11Verdict::NoXauth);
}

#[test]
fn without_a_local_display_nothing_is_forwarded() {
    assert_eq!(
        verdict(None, &answer("", "yes"), ""),
        X11Verdict::NoLocalDisplay
    );
    assert_eq!(verdict(Some(" "), "", ""), X11Verdict::NoLocalDisplay);
}

#[test]
fn a_failed_connection_says_why() {
    let local = Some(":0");
    assert_eq!(
        verdict(
            local,
            "",
            "ops@web: Permission denied (publickey,password).\n"
        ),
        X11Verdict::NeedsLogin
    );
    assert_eq!(
        verdict(
            local,
            "",
            "ssh: connect to host web port 22: Connection refused\n\n"
        ),
        X11Verdict::CouldNotConnect("ssh: connect to host web port 22: Connection refused".into())
    );
    assert_eq!(
        verdict(local, "", ""),
        X11Verdict::CouldNotConnect("ssh exited without an answer".into())
    );
}

#[test]
fn messages_name_the_fix() {
    assert!(X11Verdict::ServerRefuses
        .message("web")
        .contains("X11Forwarding yes"));
    assert!(X11Verdict::NoXauth.message("web").contains("Install xauth"));
    assert!(X11Verdict::Works(":10".into()).works());
    assert!(!X11Verdict::NeedsLogin.works());
}
