#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn deb_packaging_script_creates_installable_package() {
    if Command::new("dpkg-deb").arg("--version").output().is_err() {
        eprintln!("skipping: dpkg-deb unavailable");
        return;
    }

    let repo = env!("CARGO_MANIFEST_DIR");
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let out_dir = std::env::temp_dir().join(format!("openxterm-deb-test-{unique}"));
    std::fs::create_dir_all(&out_dir).expect("create out dir");

    let output = Command::new("bash")
        .arg(format!("{repo}/packaging/deb/build.sh"))
        .env("OPENXTERM_PACKAGE_OUT_DIR", &out_dir)
        .output()
        .expect("run deb build script");
    assert!(
        output.status.success(),
        "deb build should succeed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let artifact = out_dir.join(format!("openxterm_{}_amd64.deb", env!("CARGO_PKG_VERSION")));
    assert!(artifact.is_file(), "expected {artifact:?}");

    let info = Command::new("dpkg-deb")
        .arg("--info")
        .arg(&artifact)
        .output()
        .expect("inspect deb");
    let info_text = String::from_utf8_lossy(&info.stdout).into_owned();
    assert!(info_text.contains("Package: openxterm"), "{info_text}");
    assert!(info_text.contains("Architecture: amd64"), "{info_text}");
    // Depends is derived by asking dpkg which package ships each library the
    // binary needs, so this asserts the shape rather than a frozen string.
    assert!(
        info_text.contains("Depends: "),
        "the package must declare dependencies: {info_text}"
    );
    // The GUI backends are dlopened by winit and glutin, so they never appear
    // in DT_NEEDED and `openxterm --version` starts happily without them --
    // the failure lands later, when a window is opened. They used to be
    // undeclared entirely, and no gate could have noticed.
    for expected in [
        "libegl1",
        "libgl1",
        "libx11-6",
        "libx11-xcb1",
        "libwayland-client0",
        "libwayland-egl1",
        "libxkbcommon0",
    ] {
        assert!(
            info_text.contains(expected),
            "dlopened backend {expected} must be declared: {info_text}"
        );
    }
    // The linker-recorded libraries, and the programs invoked by name.
    for expected in ["libc6", "libgcc-s1", "openssh-client"] {
        assert!(
            info_text.contains(expected),
            "{expected} must be declared: {info_text}"
        );
    }

    let contents = Command::new("dpkg-deb")
        .arg("--contents")
        .arg(&artifact)
        .output()
        .expect("list deb contents");
    let listing = String::from_utf8_lossy(&contents.stdout).into_owned();
    assert!(listing.contains("./usr/bin/openxterm"), "{listing}");
    assert!(
        listing.contains("./usr/share/applications/openxterm.desktop"),
        "{listing}"
    );
    for font in ["OpenXtermSymbols", "Geist"] {
        assert!(
            listing.contains(&format!("./usr/share/doc/openxterm/{font}-LICENSE.txt")),
            "bundled font license must ship with the Debian package: {listing}"
        );
    }
    assert!(
        listing.contains("./usr/share/doc/openxterm/egui-fonts/Ubuntu-UFL-1.0.txt"),
        "egui's embedded font licenses must ship with the Debian package: {listing}"
    );
    assert!(artifact.with_extension("deb.sha256").exists());

    let extract_dir = out_dir.join("extract");
    let extract = Command::new("dpkg-deb")
        .arg("--extract")
        .arg(&artifact)
        .arg(&extract_dir)
        .output()
        .expect("extract deb");
    assert!(extract.status.success(), "deb should extract cleanly");
    let architecture = Command::new("bash")
        .arg(format!("{repo}/packaging/verify-x86_64.sh"))
        .arg(extract_dir.join("usr/bin/openxterm"))
        .output()
        .expect("inspect packaged executable architecture");
    assert!(
        architecture.status.success(),
        "Debian executable must be x86_64: {}",
        String::from_utf8_lossy(&architecture.stderr)
    );

    std::fs::remove_dir_all(out_dir).expect("remove temporary package output directory");
}

#[test]
fn deb_packaging_rejects_non_amd64_architecture_before_build() {
    let repo = env!("CARGO_MANIFEST_DIR");
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("openxterm-deb-arch-reject-{unique}"));
    let fake_bin = root.join("bin");
    std::fs::create_dir_all(&fake_bin).expect("create fake bin directory");
    let fake_cargo = fake_bin.join("cargo");
    std::fs::write(
        &fake_cargo,
        "#!/bin/sh\nprintf 'unexpected cargo invocation\\n' >&2\nexit 99\n",
    )
    .expect("write fake cargo");
    std::fs::set_permissions(&fake_cargo, std::fs::Permissions::from_mode(0o755))
        .expect("make fake cargo executable");
    let path = format!(
        "{}:{}",
        fake_bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let output = Command::new("bash")
        .arg(format!("{repo}/packaging/deb/build.sh"))
        .env("PATH", path)
        .env("OPENXTERM_DEB_ARCH", "i386")
        .env("OPENXTERM_PACKAGE_OUT_DIR", root.join("out"))
        .output()
        .expect("run deb packaging script");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !output.status.success(),
        "unsupported architecture must fail"
    );
    assert!(stderr.contains("amd64"), "{stderr}");
    assert!(!stderr.contains("unexpected cargo invocation"), "{stderr}");

    std::fs::remove_dir_all(root).expect("remove temporary architecture test directory");
}
