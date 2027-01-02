use std::process::Command;

#[test]
fn binary_prints_name_and_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .arg("--version")
        .output()
        .expect("failed to run openxterm binary");

    assert!(
        output.status.success(),
        "--version should exit successfully"
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf-8");
    assert!(
        stdout.trim().starts_with("OpenXterm "),
        "version output should start with product name, got: {stdout:?}"
    );
}

/// The first line is exactly `OpenXterm <version>` (install.sh compares it);
/// the second names the commit. Built from this checkout, that is its HEAD.
#[test]
fn version_names_the_commit_on_its_own_line() {
    let output = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .arg("--version")
        .output()
        .expect("failed to run openxterm binary");
    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf-8");
    let mut lines = stdout.lines();
    assert_eq!(
        lines.next(),
        Some(format!("OpenXterm {}", env!("CARGO_PKG_VERSION")).as_str())
    );
    let commit_line = lines.next().expect("a second line naming the commit");
    assert!(commit_line.starts_with("commit "), "{commit_line:?}");

    let head = Command::new("git")
        .args(["-C", env!("CARGO_MANIFEST_DIR"), "rev-parse", "HEAD"])
        .output();
    if let Some(head) = head.ok().filter(|head| head.status.success()) {
        let head = String::from_utf8_lossy(&head.stdout);
        assert!(
            commit_line.starts_with(&format!("commit {}", &head.trim()[..12])),
            "built from a checkout, --version should name its HEAD: {commit_line:?}"
        );
    }
}

#[test]
fn binary_prints_help_with_project_summary() {
    let output = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .arg("--help")
        .output()
        .expect("failed to run openxterm binary");

    assert!(output.status.success(), "--help should exit successfully");
    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf-8");
    assert!(stdout.contains(openxterm::SUMMARY));
    assert!(stdout.contains("Usage:"));
    assert!(stdout.contains("--version"));
    assert!(stdout.contains("--cli"));
    assert!(stdout.contains("--gui-plan"));
}

#[test]
fn binary_defaults_to_gui_launcher_in_dry_run_mode() {
    let output = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .env("OPENXTERM_GUI_DRY_RUN", "1")
        .output()
        .expect("failed to run openxterm binary");

    assert!(
        output.status.success(),
        "default launch should exit successfully"
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf-8");
    assert!(stdout.contains("program: native eframe workstation"));
    assert!(stdout.contains("sidebar: Sessions"));
    assert!(stdout.contains("OpenXterm"));
    assert!(stdout.contains("SSH Sessions"));
    assert!(stdout.contains("SFTP Browser"));
    assert!(stdout.contains("Secure Credentials"));
}

#[test]
fn binary_can_print_gui_launch_plan_without_starting_the_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .arg("--gui-plan")
        .output()
        .expect("failed to run openxterm binary");

    assert!(
        output.status.success(),
        "--gui-plan should exit successfully"
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf-8");
    assert!(stdout.contains("program: native eframe workstation"));
    assert!(stdout.contains("Local Terminal"));
    assert!(stdout.contains("Port Forwarding"));
}

#[test]
fn binary_can_still_print_cli_status_screen() {
    let output = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .arg("--cli")
        .output()
        .expect("failed to run openxterm binary");

    assert!(output.status.success(), "--cli should exit successfully");
    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf-8");
    assert!(stdout.contains("OpenXterm"));
    assert!(stdout.contains("GUI workstation"));
}

/// The release scripts read the first line and close the pipe.
#[test]
fn the_version_is_written_in_one_piece() {
    use std::io::Read;

    let mut child = Command::new(env!("CARGO_BIN_EXE_openxterm"))
        .arg("--version")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("failed to run openxterm binary");
    let mut first = [0; 4096];
    let read = child.stdout.take().unwrap().read(&mut first).unwrap();
    let first = String::from_utf8_lossy(&first[..read]);
    assert_eq!(first.lines().count(), 2, "{first:?}");
    assert!(child.wait().unwrap().success());
}
