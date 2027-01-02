//! `packaging/rpm/build.sh` and `packaging/appimage/build.sh`: what they refuse
//! before compiling anything, and, where rpmbuild is installed, the .rpm they
//! make. The full builds of both run in the release container
//! (`tools/build-release-in-container.sh`), which `tools/install-smoke.sh`
//! then installs and launches on a clean Fedora.
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let root =
        std::env::temp_dir().join(format!("openxterm-packaging-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scratch(root)
}

/// Run `script` with a `cargo` on PATH that fails loudly, so a refusal that
/// came too late (after a build started) shows up in stderr.
fn run_without_cargo(root: &Path, script: &str, env: &[(&str, &str)]) -> Output {
    let fake_bin = root.join("bin");
    std::fs::create_dir_all(&fake_bin).unwrap();
    for tool in ["cargo", "rpmbuild", "mksquashfs"] {
        let path = fake_bin.join(tool);
        let body = if tool == "cargo" {
            "#!/bin/sh\nprintf 'unexpected cargo invocation\\n' >&2\nexit 99\n"
        } else {
            // Present, so the scripts get past their tool check.
            "#!/bin/sh\nexit 0\n"
        };
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!(
        "{}:{}",
        fake_bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut command = Command::new("bash");
    command
        .arg(repo().join(script))
        .env("PATH", path)
        .env("OPENXTERM_PACKAGE_OUT_DIR", root.join("out"))
        .env("OPENXTERM_BUILD_CACHE", root.join("cache"));
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().unwrap()
}

#[test]
fn both_builders_reject_a_non_x86_64_architecture_before_building() {
    for (script, variable) in [
        ("packaging/rpm/build.sh", "OPENXTERM_RPM_ARCH"),
        ("packaging/appimage/build.sh", "OPENXTERM_APPIMAGE_ARCH"),
    ] {
        let dir = scratch("arch");
        let output = run_without_cargo(&dir.0, script, &[(variable, "i686")]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{script} must refuse i686");
        assert!(stderr.contains("x86_64"), "{script}: {stderr}");
        assert!(
            !stderr.contains("unexpected cargo invocation"),
            "{script}: {stderr}"
        );
    }
}

#[test]
fn the_appimage_refuses_a_runtime_that_does_not_match_the_pinned_digest() {
    let dir = scratch("runtime");
    let runtime = dir.0.join("runtime-x86_64");
    std::fs::write(&runtime, "not the pinned runtime\n").unwrap();
    let output = run_without_cargo(
        &dir.0,
        "packaging/appimage/build.sh",
        &[("OPENXTERM_APPIMAGE_RUNTIME", runtime.to_str().unwrap())],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("pinned digest"), "{stderr}");
    assert!(!stderr.contains("unexpected cargo invocation"), "{stderr}");
    assert!(!dir
        .0
        .join("out")
        .join(format!(
            "OpenXterm-{}-x86_64.AppImage",
            env!("CARGO_PKG_VERSION")
        ))
        .exists());
}

#[test]
fn the_appimage_runtime_is_pinned_to_a_dated_release_by_digest() {
    let script = std::fs::read_to_string(repo().join("packaging/appimage/build.sh")).unwrap();
    let release = script
        .lines()
        .find_map(|line| line.strip_prefix("RUNTIME_RELEASE="))
        .expect("RUNTIME_RELEASE");
    assert!(
        release.len() == 8 && release.chars().all(|c| c.is_ascii_digit()),
        "a dated release, never `continuous`: {release}"
    );
    let digest = script
        .lines()
        .find_map(|line| line.strip_prefix("RUNTIME_SHA256="))
        .expect("RUNTIME_SHA256");
    assert_eq!(digest.len(), 64, "{digest}");
    assert!(digest.chars().all(|c| c.is_ascii_hexdigit()), "{digest}");
}

#[test]
fn rpm_packaging_script_creates_a_package_requiring_its_runtime_libraries() {
    if Command::new("rpmbuild").arg("--version").output().is_err() {
        eprintln!("skipping: rpmbuild unavailable");
        return;
    }
    let dir = scratch("rpm");
    let output = Command::new("bash")
        .arg(repo().join("packaging/rpm/build.sh"))
        .env("OPENXTERM_PACKAGE_OUT_DIR", &dir.0)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "rpm build should succeed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let artifact = dir.0.join(format!(
        "openxterm-{}-1.x86_64.rpm",
        env!("CARGO_PKG_VERSION")
    ));
    assert!(artifact.is_file(), "expected {artifact:?}");
    assert!(dir
        .0
        .join(format!(
            "openxterm-{}-1.x86_64.rpm.sha256",
            env!("CARGO_PKG_VERSION")
        ))
        .is_file());

    let requires = Command::new("rpm")
        .arg("-qpR")
        .arg(&artifact)
        .output()
        .unwrap();
    let requires = String::from_utf8_lossy(&requires.stdout).into_owned();
    // The dlopened GUI backends never appear in DT_NEEDED, so they are
    // declared by hand; ssh is executed by name.
    for expected in [
        "libEGL.so.1()(64bit)",
        "libwayland-client.so.0()(64bit)",
        "libxkbcommon-x11.so.0()(64bit)",
        "libc.so.6()(64bit)",
        "/usr/bin/ssh",
    ] {
        assert!(
            requires.lines().any(|line| line == expected),
            "{expected} must be required: {requires}"
        );
    }
    let listing = Command::new("rpm")
        .arg("-qpl")
        .arg(&artifact)
        .output()
        .unwrap();
    let listing = String::from_utf8_lossy(&listing.stdout).into_owned();
    for expected in [
        "/usr/bin/openxterm",
        "/usr/share/applications/openxterm.desktop",
        "/usr/share/icons/hicolor/scalable/apps/openxterm.svg",
        "/usr/share/licenses/openxterm/egui-fonts/Ubuntu-UFL-1.0.txt",
    ] {
        assert!(
            listing.lines().any(|line| line == expected),
            "{expected}: {listing}"
        );
    }
}
