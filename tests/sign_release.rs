//! `tools/sign-release.sh`, run on local release files with a throwaway key
//! (`--from-dir`, so nothing is downloaded or uploaded). What it produces must
//! be exactly what `packaging/install.sh` accepts.
#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn gpg(home: &Path, args: &[&str]) -> Output {
    Command::new("gpg")
        .arg("--homedir")
        .arg(home)
        .arg("--batch")
        .args(args)
        .output()
        .expect("gpg is needed for the signing tests")
}

/// A release directory as CI publishes one, for `version`.
fn release(dir: &Path, version: &str) {
    let stage = dir.join("stage/openxterm");
    fs::create_dir_all(&stage).unwrap();
    fs::write(stage.join("VERSION"), format!("{version}\n")).unwrap();
    let tarball = format!("openxterm-{version}-linux-x86_64.tar.gz");
    let deb = format!("openxterm_{version}_amd64.deb");
    assert!(Command::new("tar")
        .args(["-czf", &format!("../{tarball}"), "openxterm"])
        .current_dir(dir.join("stage"))
        .status()
        .unwrap()
        .success());
    fs::remove_dir_all(dir.join("stage")).unwrap();
    fs::write(dir.join(&deb), "not really a deb\n").unwrap();
    let sbom = format!("openxterm-{version}.cdx.json");
    fs::write(dir.join(&sbom), "{\"bomFormat\": \"CycloneDX\"}\n").unwrap();
    let rpm = format!("openxterm-{version}-1.x86_64.rpm");
    fs::write(dir.join(&rpm), "not really an rpm\n").unwrap();
    let appimage = format!("OpenXterm-{version}-x86_64.AppImage");
    fs::write(dir.join(&appimage), "not really an AppImage\n").unwrap();
    fs::copy(repo().join("packaging/install.sh"), dir.join("install.sh")).unwrap();
    for name in [&tarball, &deb, &sbom, &rpm, &appimage] {
        let sums = Command::new("sha256sum")
            .arg(name)
            .current_dir(dir)
            .output()
            .unwrap();
        fs::write(dir.join(format!("{name}.sha256")), sums.stdout).unwrap();
    }
}

fn setup(name: &str) -> (Scratch, PathBuf, String, PathBuf) {
    setup_expiring(name, "never")
}

/// A throwaway signing key expiring at `expiry` (gpg's syntax: `never`,
/// `seconds=N`, …).
fn setup_expiring(name: &str, expiry: &str) -> (Scratch, PathBuf, String, PathBuf) {
    let root =
        std::env::temp_dir().join(format!("openxterm-sign-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let scratch = Scratch(root.clone());
    let home = root.join("gnupg");
    fs::create_dir_all(&home).unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    let made = gpg(
        &home,
        &[
            "--passphrase",
            "",
            "--quick-generate-key",
            "release <release@example.invalid>",
            "ed25519",
            "sign",
            expiry,
        ],
    );
    assert!(made.status.success(), "{}", text(&made));
    let listing = gpg(&home, &["--with-colons", "--list-keys"]);
    let fingerprint = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .find_map(|line| {
            line.strip_prefix("fpr:")
                .map(|rest| rest.trim_matches(':').to_string())
        })
        .unwrap();
    let public = root.join("key.asc");
    fs::write(
        &public,
        gpg(&home, &["--armor", "--export", &fingerprint]).stdout,
    )
    .unwrap();
    (scratch, home, fingerprint, public)
}

fn sign(home: &Path, fingerprint: &str, public: &Path, args: &[&str]) -> Output {
    Command::new("bash")
        .arg(repo().join("tools/sign-release.sh"))
        .args(args)
        .env("GNUPGHOME", home)
        .env("OPENXTERM_SIGNING_FINGERPRINT", fingerprint)
        .env("OPENXTERM_SIGNING_PUBLIC_KEY", public)
        .output()
        .unwrap()
}

#[test]
fn signs_every_published_file_and_verifies_against_the_public_key() {
    let (scratch, home, fingerprint, public) = setup("signs");
    let dir = scratch.0.join("release");
    release(&dir, "0.2.0");
    let out = scratch.0.join("out");
    let output = sign(
        &home,
        &fingerprint,
        &public,
        &[
            "v0.2.0",
            "--from-dir",
            dir.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
    );
    assert!(output.status.success(), "{}", text(&output));
    assert!(text(&output).contains(&format!("Good signature by {fingerprint}")));
    assert!(text(&output).contains("Not uploaded"));

    let sums = fs::read_to_string(out.join("SHA256SUMS")).unwrap();
    for name in [
        "openxterm-0.2.0-linux-x86_64.tar.gz",
        "openxterm_0.2.0_amd64.deb",
        "openxterm-0.2.0.cdx.json",
        "openxterm-0.2.0-1.x86_64.rpm",
        "OpenXterm-0.2.0-x86_64.AppImage",
        "install.sh",
    ] {
        assert!(
            sums.lines()
                .any(|line| line.ends_with(&format!("  {name}"))),
            "{name} missing from {sums}"
        );
    }
    let verify = gpg(
        &home,
        &[
            "--verify",
            out.join("SHA256SUMS.asc").to_str().unwrap(),
            out.join("SHA256SUMS").to_str().unwrap(),
        ],
    );
    assert!(verify.status.success(), "{}", text(&verify));
}

#[test]
fn refuses_to_sign_a_damaged_or_mislabelled_release() {
    let (scratch, home, fingerprint, public) = setup("refuses");
    let dir = scratch.0.join("release");
    release(&dir, "0.2.0");
    let run = |tag: &str| {
        sign(
            &home,
            &fingerprint,
            &public,
            &[tag, "--from-dir", dir.to_str().unwrap(), "--dry-run"],
        )
    };

    // A tag whose tarball is not there.
    assert!(!run("v0.3.0").status.success());

    // A deb that no longer matches its checksum.
    fs::write(dir.join("openxterm_0.2.0_amd64.deb"), "altered\n").unwrap();
    let output = run("v0.2.0");
    assert!(!output.status.success(), "{}", text(&output));

    // An AppImage that no longer matches its checksum.
    release(&dir, "0.2.0");
    fs::write(dir.join("OpenXterm-0.2.0-x86_64.AppImage"), "altered\n").unwrap();
    let output = run("v0.2.0");
    assert!(!output.status.success(), "{}", text(&output));

    // Not a tag.
    assert!(!run("0.2.0; rm -rf ~").status.success());
}

#[test]
fn refuses_when_the_signature_is_not_by_the_published_key() {
    let (scratch, home, fingerprint, _public) = setup("wrong-key");
    let dir = scratch.0.join("release");
    release(&dir, "0.2.0");
    // The "published" key is the real OpenXterm one, which did not sign this.
    let output = sign(
        &home,
        &fingerprint,
        &repo().join("packaging/signing-key.asc"),
        &["v0.2.0", "--from-dir", dir.to_str().unwrap(), "--dry-run"],
    );
    assert!(!output.status.success(), "{}", text(&output));
    assert!(
        text(&output).contains("nothing uploaded"),
        "{}",
        text(&output)
    );
}

#[test]
fn an_expired_release_key_signs_nothing() {
    let (scratch, home, fingerprint, public) = setup_expiring("expired", "seconds=1");
    std::thread::sleep(std::time::Duration::from_secs(2));
    let dir = scratch.0.join("release");
    release(&dir, "0.2.0");
    let output = sign(
        &home,
        &fingerprint,
        &public,
        &["v0.2.0", "--from-dir", dir.to_str().unwrap(), "--dry-run"],
    );
    assert!(!output.status.success(), "{}", text(&output));
    assert!(text(&output).contains("expired"), "{}", text(&output));
}

#[test]
fn an_altered_sbom_is_not_signed() {
    let (scratch, home, fingerprint, public) = setup("sbom");
    let dir = scratch.0.join("release");
    release(&dir, "0.2.0");
    fs::write(dir.join("openxterm-0.2.0.cdx.json"), "{}\n").unwrap();
    let output = sign(
        &home,
        &fingerprint,
        &public,
        &["v0.2.0", "--from-dir", dir.to_str().unwrap(), "--dry-run"],
    );
    assert!(!output.status.success(), "{}", text(&output));
}
