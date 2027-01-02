//! The local release gate's own command line. Running the gate itself means
//! building and testing the whole project, so that is left to the script.
#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/release-check.sh")
}

#[test]
fn help_names_every_check_and_how_to_get_its_tools() {
    let output = Command::new("bash")
        .arg(script())
        .arg("--help")
        .output()
        .expect("the release check should be runnable");
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    for expected in [
        "--artifacts",
        "--quick",
        "SHA256SUMS",
        "OPENXTERM_SIGNING_KEY",
        "cargo install cargo-deny --locked",
        "gitleaks",
    ] {
        assert!(
            help.contains(expected),
            "--help does not mention {expected}:\n{help}"
        );
    }
}

#[test]
fn an_unknown_argument_or_a_keyless_sign_is_refused_before_any_check_runs() {
    for args in [
        &["--fast"][..],
        &["--sign"][..],
        &["--quick", "--artifacts"][..],
    ] {
        let output = Command::new("bash")
            .arg(script())
            .args(args)
            .output()
            .expect("the release check should be runnable");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            !String::from_utf8_lossy(&output.stdout).contains("==> Format"),
            "{args:?} started running checks"
        );
    }
}
