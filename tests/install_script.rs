//! `packaging/install.sh`, run for real against fake releases in a temporary
//! directory: first install, update, a no-op on the current version, a
//! `--check` that changes nothing, rollback when the new binary will not run,
//! an interrupted replacement, integrity and signature failures, archive
//! traversal, unsupported machines, and uninstall.
//!
//! Nothing touches the network: every run passes `--from-dir`. The fake
//! release binaries are tiny C programs that answer `--version` with whatever
//! version the test asks for, so two releases can be told apart.
#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh directory for one test, removed when it is dropped, with its own
/// release key: a throwaway key stands in for the OpenXterm release key, and
/// [`Scratch::installer`] is the shipped installer re-keyed to it, so every
/// test runs the signature-required path the real installer takes.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let scratch = Self::bare(name);
        let key = test_key(&scratch, "release");
        let rekeyed = with_release_key(&shipped_installer_text(), &key);
        fs::create_dir_all(scratch.path("installer")).unwrap();
        fs::write(scratch.installer(), rekeyed).unwrap();
        fs::create_dir_all(scratch.path("unanchored")).unwrap();
        fs::write(
            scratch.path("unanchored/install.sh"),
            without_release_key(&shipped_installer_text()),
        )
        .unwrap();
        scratch
    }

    /// The installer under test: the shipped one, trusting this scratch's key.
    fn installer(&self) -> PathBuf {
        self.path("installer/install.sh")
    }

    /// The installer with its release-key block emptied, as a build without
    /// a key would be: it checks integrity only, and must say so.
    fn unanchored_installer(&self) -> PathBuf {
        self.path("unanchored/install.sh")
    }

    fn key(&self) -> TestKey {
        TestKey {
            home: self.path("gnupg-release"),
            fingerprint: fs::read_to_string(self.path("gnupg-release/fingerprint")).unwrap(),
        }
    }

    fn bare(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "openxterm-install-test-{}-{}-{name}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, rest: &str) -> PathBuf {
        self.0.join(rest)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sh(argv: &[&str], dir: &Path) {
    let status = Command::new(argv[0])
        .args(&argv[1..])
        .current_dir(dir)
        .status()
        .unwrap_or_else(|error| panic!("{argv:?}: {error}"));
    assert!(status.success(), "{argv:?} failed");
}

/// Compile a stand-in OpenXterm that prints `OpenXterm <version>`. With
/// `fail_in_place` it runs fine from the installer's staging directory but
/// exits 1 once moved into a `bin/openxterm` outside it, which is the case
/// rollback exists for.
fn stub_binary(out: &Path, version: &str, fail_in_place: bool) {
    let source = out.with_extension("c");
    fs::write(
        &source,
        r#"#include <stdio.h>
#include <string.h>
#include <unistd.h>
int main(int argc, char **argv) {
#ifdef FAIL_IN_PLACE
    char self[4096];
    ssize_t n = readlink("/proc/self/exe", self, sizeof self - 1);
    if (n > 0) {
        self[n] = 0;
        if (strstr(self, "/bin/openxterm") && !strstr(self, "/unpacked/")) return 1;
    }
#endif
    if (argc > 1 && strcmp(argv[1], "--version") == 0) printf("OpenXterm %s\n", VERSION);
    return 0;
}
"#,
    )
    .unwrap();
    let mut cc = Command::new("cc");
    cc.arg(format!("-DVERSION=\"{version}\""));
    if fail_in_place {
        cc.arg("-DFAIL_IN_PLACE");
    }
    let status = cc
        .arg("-o")
        .arg(out)
        .arg(&source)
        .status()
        .expect("a C compiler (cc) is needed to build the stand-in binaries");
    assert!(status.success(), "cc failed");
}

struct Release {
    dir: PathBuf,
    tarball: PathBuf,
}

/// A release directory holding `openxterm-<version>-linux-x86_64.tar.gz` and
/// its `.sha256`, laid out as `packaging/tarball/build.sh` lays one out.
fn release(scratch: &Scratch, name: &str, version: &str, fail_in_place: bool) -> Release {
    let dir = scratch.path(name);
    let stage = dir.join("stage/openxterm");
    fs::create_dir_all(stage.join("bin")).unwrap();
    fs::create_dir_all(stage.join("share/applications")).unwrap();
    for icon in [
        "scalable/apps/openxterm.svg",
        "symbolic/apps/openxterm-symbolic.svg",
        "48x48/apps/openxterm.png",
    ] {
        let to = stage.join("share/icons/hicolor").join(icon);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(repo().join("assets/icons/hicolor").join(icon), to).unwrap();
    }
    stub_binary(&stage.join("bin/openxterm"), version, fail_in_place);
    fs::copy(scratch.installer(), stage.join("install.sh")).unwrap();
    fs::copy(
        repo().join("packaging/share/openxterm.desktop"),
        stage.join("share/applications/openxterm.desktop"),
    )
    .unwrap();
    fs::write(stage.join("README.md"), "readme\n").unwrap();
    fs::write(stage.join("LICENSE"), "license\n").unwrap();
    fs::write(stage.join("VERSION"), format!("{version}\n")).unwrap();
    let name = format!("openxterm-{version}-linux-x86_64.tar.gz");
    sh(
        &["tar", "-czf", &format!("../{name}"), "openxterm"],
        &dir.join("stage"),
    );
    fs::remove_dir_all(dir.join("stage")).unwrap();
    write_checksum(&dir, &name);
    sign_dir(&dir, &name, &scratch.key());
    Release {
        tarball: dir.join(&name),
        dir,
    }
}

fn write_checksum(dir: &Path, name: &str) {
    let output = Command::new("sha256sum")
        .arg(name)
        .current_dir(dir)
        .output()
        .unwrap();
    fs::write(dir.join(format!("{name}.sha256")), output.stdout).unwrap();
}

/// Run an installer with `HOME` inside the scratch directory, so nothing real
/// is ever touched, and `extra_path` (fake commands) first on `PATH`.
fn run(installer: &Path, scratch: &Scratch, args: &[&str], extra_path: Option<&Path>) -> Output {
    let mut path = std::env::var("PATH").unwrap_or_default();
    if let Some(extra) = extra_path {
        path = format!("{}:{path}", extra.display());
    }
    Command::new("bash")
        .arg(installer)
        .args(args)
        .env("HOME", scratch.path("home"))
        .env("TMPDIR", scratch.path(""))
        .env("PATH", path)
        // No real network in a test, ever: anything that slipped past
        // --from-dir fails fast here instead of reaching GitHub.
        .env("https_proxy", "http://127.0.0.1:9")
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .output()
        .unwrap()
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn shipped_installer() -> PathBuf {
    repo().join("packaging/install.sh")
}

fn shipped_installer_text() -> String {
    fs::read_to_string(shipped_installer()).unwrap()
}

/// `text` with its release-key block replaced.
fn replace_release_key(text: &str, fingerprint: &str, key: &str) -> String {
    let start = text
        .find("# BEGIN RELEASE KEY")
        .expect("a release key block");
    let end = text.find("# END RELEASE KEY").expect("its end");
    format!(
        "{}# BEGIN RELEASE KEY\nRELEASE_KEY_FINGERPRINT={fingerprint}\nRELEASE_KEY='{key}'\n{}",
        &text[..start],
        &text[end..]
    )
}

fn with_release_key(text: &str, key: &TestKey) -> String {
    let exported = Command::new("gpg")
        .arg("--homedir")
        .arg(&key.home)
        .args(["--batch", "--armor", "--export", &key.fingerprint])
        .output()
        .unwrap();
    replace_release_key(
        text,
        &key.fingerprint,
        String::from_utf8_lossy(&exported.stdout).trim_end(),
    )
}

fn without_release_key(text: &str) -> String {
    replace_release_key(text, "", "")
}

fn installed_version(prefix: &Path) -> String {
    let output = Command::new(prefix.join("bin/openxterm"))
        .arg("--version")
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn install(scratch: &Scratch, release: &Release) -> PathBuf {
    let prefix = scratch.path("prefix");
    let output = run(
        &scratch.installer(),
        scratch,
        &[
            "--from-dir",
            release.dir.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
        ],
        None,
    );
    assert!(output.status.success(), "{}", text(&output));
    prefix
}

/// A command named `name` on a fake PATH that prints `stdout` and exits
/// `status`, standing in for `uname` or `getconf`.
fn fake_command(dir: &Path, name: &str, script: &str) {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn no_leftovers(prefix: &Path) {
    assert!(
        !prefix.join("bin/.openxterm.new").exists(),
        "a half-installed binary was left behind"
    );
}

#[test]
fn first_install_puts_the_binary_desktop_entry_and_its_own_updater_in_place() {
    let scratch = Scratch::new("first");
    let rel = release(&scratch, "r1", "0.1.0", false);
    let prefix = install(&scratch, &rel);

    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
    let manifest = fs::read_to_string(prefix.join("share/openxterm/install-manifest")).unwrap();
    assert!(manifest.contains("version=0.1.0"), "{manifest}");
    assert!(
        manifest.contains("verified=checksum and signature"),
        "{manifest}"
    );

    // Launchable from the menu even without ~/.local/bin on PATH.
    let desktop = fs::read_to_string(prefix.join("share/applications/openxterm.desktop")).unwrap();
    let exec = format!("Exec={}", prefix.join("bin/openxterm").display());
    assert!(desktop.lines().any(|line| line == exec), "{desktop}");

    // The copy that will update this installation is the verified one.
    let updater = prefix.join("share/openxterm/install.sh");
    assert_eq!(
        fs::read(&updater).unwrap(),
        fs::read(scratch.installer()).unwrap(),
        "the installed updater should be the installer from the tarball"
    );
    assert!(prefix.join("share/doc/openxterm/LICENSE").is_file());
    // The desktop entry's Icon=openxterm resolves to the shipped icon.
    assert!(
        desktop.lines().any(|line| line == "Icon=openxterm"),
        "{desktop}"
    );
    for icon in [
        "scalable/apps/openxterm.svg",
        "symbolic/apps/openxterm-symbolic.svg",
        "48x48/apps/openxterm.png",
    ] {
        assert!(
            prefix.join("share/icons/hicolor").join(icon).is_file(),
            "{icon}"
        );
    }
    let manifest = fs::read_to_string(prefix.join("share/openxterm/install-manifest")).unwrap();
    // The stand-in reports no commit line, so none is invented.
    assert!(manifest.contains("commit=unknown"), "{manifest}");
    no_leftovers(&prefix);
}

#[test]
fn check_reports_an_update_without_changing_anything_and_update_installs_it() {
    let scratch = Scratch::new("update");
    let old = release(&scratch, "r1", "0.1.0", false);
    let new = release(&scratch, "r2", "0.2.0", false);
    let prefix = install(&scratch, &old);
    let updater = prefix.join("share/openxterm/install.sh");
    let manifest_before = fs::read(prefix.join("share/openxterm/install-manifest")).unwrap();
    let prefix_arg = prefix.to_str().unwrap();

    let check = run(
        &updater,
        &scratch,
        &[
            "--from-dir",
            new.dir.to_str().unwrap(),
            "--prefix",
            prefix_arg,
            "--check",
        ],
        None,
    );
    assert_eq!(check.status.code(), Some(10), "{}", text(&check));
    assert!(
        text(&check).contains("v0.2.0 is available"),
        "{}",
        text(&check)
    );
    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
    assert_eq!(
        fs::read(prefix.join("share/openxterm/install-manifest")).unwrap(),
        manifest_before,
        "--check must not modify the installation"
    );

    let update = run(
        &updater,
        &scratch,
        &[
            "--from-dir",
            new.dir.to_str().unwrap(),
            "--prefix",
            prefix_arg,
        ],
        None,
    );
    assert!(update.status.success(), "{}", text(&update));
    assert!(text(&update).contains("Updated OpenXterm 0.1.0 to 0.2.0"));
    assert_eq!(installed_version(&prefix), "OpenXterm 0.2.0");
    let previous = Command::new(prefix.join("bin/.openxterm.previous"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&previous.stdout).trim(),
        "OpenXterm 0.1.0"
    );

    let current = run(
        &updater,
        &scratch,
        &[
            "--from-dir",
            new.dir.to_str().unwrap(),
            "--prefix",
            prefix_arg,
            "--check",
        ],
        None,
    );
    assert_eq!(current.status.code(), Some(0), "{}", text(&current));
    assert!(text(&current).contains("up to date"));

    let again = run(
        &updater,
        &scratch,
        &[
            "--from-dir",
            new.dir.to_str().unwrap(),
            "--prefix",
            prefix_arg,
        ],
        None,
    );
    assert!(again.status.success());
    assert!(
        text(&again).contains("already installed"),
        "{}",
        text(&again)
    );
    no_leftovers(&prefix);
}

#[test]
fn a_pre_release_is_older_than_its_release() {
    let scratch = Scratch::new("prerelease");
    let rc = release(&scratch, "rc", "0.2.0-rc.1", false);
    let final_release = release(&scratch, "final", "0.2.0", false);
    let prefix = install(&scratch, &rc);
    let check = run(
        &scratch.installer(),
        &scratch,
        &[
            "--from-dir",
            final_release.dir.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
            "--check",
        ],
        None,
    );
    assert_eq!(check.status.code(), Some(10), "{}", text(&check));
}

#[test]
fn a_new_binary_that_will_not_run_in_place_is_rolled_back() {
    let scratch = Scratch::new("rollback");
    let old = release(&scratch, "r1", "0.1.0", false);
    let broken = release(&scratch, "r2", "0.2.0", true);
    let prefix = install(&scratch, &old);

    let output = run(
        &scratch.installer(),
        &scratch,
        &[
            "--from-dir",
            broken.dir.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(1), "{}", text(&output));
    assert!(
        text(&output).contains("previous one is restored"),
        "{}",
        text(&output)
    );
    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
    let manifest = fs::read_to_string(prefix.join("share/openxterm/install-manifest")).unwrap();
    assert!(manifest.contains("version=0.1.0"), "{manifest}");
    no_leftovers(&prefix);
}

#[test]
fn an_interrupted_replacement_leaves_the_old_binary_runnable() {
    let scratch = Scratch::new("interrupt");
    let old = release(&scratch, "r1", "0.1.0", false);
    let new = release(&scratch, "r2", "0.2.0", false);
    let prefix = install(&scratch, &old);

    // The switch is the rename onto bin/openxterm; fail exactly that, as a
    // kill or a full disk at that moment would.
    let fakes = scratch.path("fakes");
    let real_mv = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v mv"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    fake_command(
        &fakes,
        "mv",
        &format!(
            "for last; do :; done\ncase \"$last\" in */bin/openxterm) echo 'mv: interrupted' >&2; exit 1;; esac\nexec {} \"$@\"",
            real_mv.trim()
        ),
    );
    let output = run(
        &scratch.installer(),
        &scratch,
        &[
            "--from-dir",
            new.dir.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
        ],
        Some(&fakes),
    );
    assert!(!output.status.success(), "{}", text(&output));
    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
    no_leftovers(&prefix);
}

#[test]
fn a_damaged_or_altered_download_installs_nothing() {
    let scratch = Scratch::new("integrity");
    let old = release(&scratch, "r1", "0.1.0", false);
    let new = release(&scratch, "r2", "0.2.0", false);
    let prefix = install(&scratch, &old);
    let prefix_arg = prefix.to_str().unwrap();
    let from = new.dir.to_str().unwrap();

    // Truncated in transit.
    let full = fs::read(&new.tarball).unwrap();
    fs::write(&new.tarball, &full[..full.len() / 2]).unwrap();
    let output = run(
        &scratch.installer(),
        &scratch,
        &["--from-dir", from, "--prefix", prefix_arg],
        None,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        text(&output).contains("checksum mismatch"),
        "{}",
        text(&output)
    );
    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");

    // A checksum file that names something else.
    fs::write(&new.tarball, &full).unwrap();
    let sums = new.dir.join("openxterm-0.2.0-linux-x86_64.tar.gz.sha256");
    let original = fs::read_to_string(&sums).unwrap();
    fs::write(
        &sums,
        original.replace("openxterm-0.2.0", "/out/openxterm-0.2.0"),
    )
    .unwrap();
    let output = run(
        &scratch.installer(),
        &scratch,
        &["--from-dir", from, "--prefix", prefix_arg],
        None,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        text(&output).contains("is not a checksum for"),
        "{}",
        text(&output)
    );

    // Missing altogether.
    fs::remove_file(&sums).unwrap();
    let output = run(
        &scratch.installer(),
        &scratch,
        &["--from-dir", from, "--prefix", prefix_arg],
        None,
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
    no_leftovers(&prefix);
}

#[test]
fn an_archive_reaching_outside_its_folder_is_refused_before_extraction() {
    let scratch = Scratch::new("traversal");
    for (case, build) in [
        ("dotdot", "mkdir -p openxterm/bin && touch escaped && tar -czf ../T openxterm openxterm/../escaped"),
        ("symlink", "mkdir -p openxterm/bin && ln -s /etc/passwd openxterm/bin/openxterm && tar -czf ../T openxterm"),
        ("outside", "mkdir -p openxterm/bin other && touch other/x && tar -czf ../T openxterm other"),
    ] {
        let dir = scratch.path(case);
        let work = dir.join("work");
        fs::create_dir_all(&work).unwrap();
        let name = "openxterm-0.3.0-linux-x86_64.tar.gz";
        sh(&["sh", "-c", &build.replace("../T", &format!("../{name}"))], &work);
        write_checksum(&dir, name);
        // Signed by the release key, so it is the archive check that refuses.
        sign_dir(&dir, name, &scratch.key());
        let prefix = scratch.path(&format!("prefix-{case}"));
        let output = run(
            &scratch.installer(),
            &scratch,
            &["--from-dir", dir.to_str().unwrap(), "--prefix", prefix.to_str().unwrap()],
            None,
        );
        assert_eq!(output.status.code(), Some(1), "{case}: {}", text(&output));
        assert!(!prefix.join("bin/openxterm").exists(), "{case}");
    }
}

#[test]
fn unsupported_machines_are_refused_before_anything_is_fetched() {
    let scratch = Scratch::new("machine");
    let rel = release(&scratch, "r1", "0.1.0", false);
    for (case, name, script) in [
        (
            "arm",
            "uname",
            "case \"$1\" in -m) echo aarch64;; *) echo Linux;; esac",
        ),
        ("old-glibc", "getconf", "echo 'glibc 2.36'"),
        ("musl", "getconf", "exit 1"),
    ] {
        let fakes = scratch.path(&format!("fakes-{case}"));
        fake_command(&fakes, name, script);
        let prefix = scratch.path(&format!("prefix-{case}"));
        let output = run(
            &scratch.installer(),
            &scratch,
            &[
                "--from-dir",
                rel.dir.to_str().unwrap(),
                "--prefix",
                prefix.to_str().unwrap(),
            ],
            Some(&fakes),
        );
        assert_eq!(output.status.code(), Some(2), "{case}: {}", text(&output));
        assert!(!prefix.join("bin/openxterm").exists(), "{case}");
    }
}

#[test]
fn a_binary_the_installer_did_not_put_there_is_not_overwritten_without_replace() {
    let scratch = Scratch::new("foreign");
    let rel = release(&scratch, "r1", "0.1.0", false);
    let prefix = scratch.path("prefix");
    fs::create_dir_all(prefix.join("bin")).unwrap();
    fs::write(prefix.join("bin/openxterm"), "a cargo install\n").unwrap();
    let args = |replace: bool| {
        let mut args = vec![
            "--from-dir".to_string(),
            rel.dir.to_str().unwrap().to_string(),
            "--prefix".to_string(),
            prefix.to_str().unwrap().to_string(),
        ];
        if replace {
            args.push("--replace".to_string());
        }
        args
    };

    let refused = run(
        &scratch.installer(),
        &scratch,
        &args(false).iter().map(String::as_str).collect::<Vec<_>>(),
        None,
    );
    assert_eq!(refused.status.code(), Some(1));
    assert!(text(&refused).contains("--replace"), "{}", text(&refused));
    assert_eq!(
        fs::read_to_string(prefix.join("bin/openxterm")).unwrap(),
        "a cargo install\n"
    );

    let replaced = run(
        &scratch.installer(),
        &scratch,
        &args(true).iter().map(String::as_str).collect::<Vec<_>>(),
        None,
    );
    assert!(replaced.status.success(), "{}", text(&replaced));
    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
}

#[test]
fn uninstall_removes_the_program_and_never_the_users_data() {
    let scratch = Scratch::new("uninstall");
    let rel = release(&scratch, "r1", "0.1.0", false);
    let prefix = install(&scratch, &rel);
    let config = scratch.path("home/.config/openxterm/sessions.json");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "{\"sessions\":[]}").unwrap();

    let output = run(
        &scratch.installer(),
        &scratch,
        &["--uninstall", "--prefix", prefix.to_str().unwrap()],
        None,
    );
    assert!(output.status.success(), "{}", text(&output));
    for gone in [
        "bin/openxterm",
        "bin/.openxterm.previous",
        "share/applications/openxterm.desktop",
        "share/icons/hicolor/scalable/apps/openxterm.svg",
        "share/icons/hicolor/symbolic/apps/openxterm-symbolic.svg",
        "share/icons/hicolor/48x48/apps/openxterm.png",
        "share/openxterm",
        "share/doc/openxterm",
    ] {
        assert!(!prefix.join(gone).exists(), "{gone} should be removed");
    }
    assert_eq!(fs::read_to_string(&config).unwrap(), "{\"sessions\":[]}");

    // And a prefix it never installed into is left alone.
    let again = run(
        &scratch.installer(),
        &scratch,
        &["--uninstall", "--prefix", prefix.to_str().unwrap()],
        None,
    );
    assert_eq!(again.status.code(), Some(1));
}

#[test]
fn a_tag_that_is_not_a_version_is_refused() {
    let scratch = Scratch::new("tag");
    let rel = release(&scratch, "r1", "0.1.0", false);
    for tag in ["0.1.0", "v1.0.0;rm -rf ~", "v1.0.0/../../x", "latest"] {
        let output = run(
            &scratch.installer(),
            &scratch,
            &["--from-dir", rel.dir.to_str().unwrap(), "--version", tag],
            None,
        );
        assert_eq!(output.status.code(), Some(2), "{tag}: {}", text(&output));
    }
}

/// A key generated for the test, in its own GnuPG home.
struct TestKey {
    home: PathBuf,
    fingerprint: String,
}

fn test_key(scratch: &Scratch, name: &str) -> TestKey {
    let home = scratch.path(&format!("gnupg-{name}"));
    fs::create_dir_all(&home).unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    let gpg = |args: &[&str]| {
        Command::new("gpg")
            .arg("--homedir")
            .arg(&home)
            .args(["--batch", "--quiet"])
            .args(args)
            .output()
            .expect("gpg is needed for the signature tests")
    };
    let made = gpg(&[
        "--passphrase",
        "",
        "--quick-generate-key",
        &format!("{name} <{name}@example.invalid>"),
        "ed25519",
        "sign",
        "never",
    ]);
    assert!(made.status.success(), "{}", text(&made));
    let listing = gpg(&["--with-colons", "--list-keys"]);
    let fingerprint = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .find_map(|line| {
            line.strip_prefix("fpr:")
                .map(|rest| rest.trim_matches(':').to_string())
        })
        .unwrap();
    fs::write(home.join("fingerprint"), &fingerprint).unwrap();
    TestKey { home, fingerprint }
}

/// `SHA256SUMS` for the tarball `name` in `dir`, signed by `key`, as
/// `tools/sign-release.sh` makes them.
fn sign_dir(dir: &Path, name: &str, key: &TestKey) {
    let sums = Command::new("sha256sum")
        .arg(name)
        .current_dir(dir)
        .output()
        .unwrap();
    fs::write(dir.join("SHA256SUMS"), sums.stdout).unwrap();
    let signed = Command::new("gpg")
        .arg("--homedir")
        .arg(&key.home)
        .args(["--batch", "--yes", "--local-user", &key.fingerprint])
        .args(["--armor", "--detach-sign", "--output"])
        .arg(dir.join("SHA256SUMS.asc"))
        .arg(dir.join("SHA256SUMS"))
        .output()
        .unwrap();
    assert!(signed.status.success(), "{}", text(&signed));
}

fn unsign(dir: &Path) {
    let _ = fs::remove_file(dir.join("SHA256SUMS"));
    let _ = fs::remove_file(dir.join("SHA256SUMS.asc"));
}

fn sign_release(rel: &Release, key: &TestKey) {
    let name = rel
        .tarball
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    sign_dir(&rel.dir, &name, key);
}

#[test]
fn only_a_release_signed_by_the_release_key_installs() {
    let scratch = Scratch::new("signed");
    let impostor = test_key(&scratch, "impostor");
    let rel = release(&scratch, "r1", "0.1.0", false);
    let prefix = scratch.path("prefix");
    let args = [
        "--from-dir",
        rel.dir.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
    ];

    // Unsigned (or its signature not uploaded yet): refused, never
    // downgraded to checksum-only.
    unsign(&rel.dir);
    let unsigned = run(&scratch.installer(), &scratch, &args, None);
    assert_eq!(unsigned.status.code(), Some(1), "{}", text(&unsigned));
    assert!(
        text(&unsigned).contains("is not signed"),
        "{}",
        text(&unsigned)
    );
    assert!(!prefix.join("bin/openxterm").exists());

    // Signed by another key: refused.
    sign_release(&rel, &impostor);
    let refused = run(&scratch.installer(), &scratch, &args, None);
    assert_eq!(refused.status.code(), Some(1), "{}", text(&refused));
    assert!(text(&refused).contains("is not signed by the OpenXterm release key"));
    assert!(!prefix.join("bin/openxterm").exists());

    // Signed by the release key, but SHA256SUMS lists another tarball: refused.
    let key = scratch.key();
    fs::write(
        rel.dir.join("SHA256SUMS"),
        format!(
            "{}  {}\n",
            "0".repeat(64),
            rel.tarball.file_name().unwrap().to_str().unwrap()
        ),
    )
    .unwrap();
    let resigned = Command::new("gpg")
        .arg("--homedir")
        .arg(&key.home)
        .args(["--batch", "--yes", "--armor", "--detach-sign", "--output"])
        .arg(rel.dir.join("SHA256SUMS.asc"))
        .arg(rel.dir.join("SHA256SUMS"))
        .output()
        .unwrap();
    assert!(resigned.status.success());
    let mismatch = run(&scratch.installer(), &scratch, &args, None);
    assert_eq!(mismatch.status.code(), Some(1), "{}", text(&mismatch));
    assert!(
        text(&mismatch).contains("does not list this tarball"),
        "{}",
        text(&mismatch)
    );

    // Signed by the release key: installed, and said so.
    sign_release(&rel, &key);
    let good = run(&scratch.installer(), &scratch, &args, None);
    assert!(good.status.success(), "{}", text(&good));
    assert!(
        text(&good).contains(&format!("signature (key {}) verified", key.fingerprint)),
        "{}",
        text(&good)
    );
    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
    let manifest = fs::read_to_string(prefix.join("share/openxterm/install-manifest")).unwrap();
    assert!(
        manifest.contains("verified=checksum and signature"),
        "{manifest}"
    );
}

/// The installer as shipped trusts exactly the key in packaging/, and that
/// key is what the fingerprint file names.
#[test]
fn the_shipped_installer_embeds_the_published_release_key() {
    let script = shipped_installer_text();
    let fingerprint = fs::read_to_string(repo().join("packaging/signing-key.fingerprint")).unwrap();
    let fingerprint = fingerprint.trim();
    let key = fs::read_to_string(repo().join("packaging/signing-key.asc")).unwrap();
    assert!(
        script.contains(&format!("RELEASE_KEY_FINGERPRINT={fingerprint}\n")),
        "install.sh's fingerprint differs from packaging/signing-key.fingerprint"
    );
    assert!(
        script.contains(&format!("RELEASE_KEY='{}'\n", key.trim_end())),
        "install.sh's key differs from packaging/signing-key.asc"
    );

    let scratch = Scratch::bare("published-key");
    let home = scratch.path("gnupg");
    fs::create_dir_all(&home).unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    let imported = Command::new("gpg")
        .arg("--homedir")
        .arg(&home)
        .args(["--batch", "--quiet", "--import"])
        .arg(repo().join("packaging/signing-key.asc"))
        .output()
        .unwrap();
    assert!(imported.status.success(), "{}", text(&imported));
    let listing = Command::new("gpg")
        .arg("--homedir")
        .arg(&home)
        .args(["--batch", "--with-colons", "--list-keys"])
        .output()
        .unwrap();
    let listed = String::from_utf8_lossy(&listing.stdout);
    let fingerprints: Vec<&str> = listed
        .lines()
        .filter_map(|line| line.strip_prefix("fpr:"))
        .map(|rest| rest.trim_matches(':'))
        .collect();
    assert_eq!(
        fingerprints,
        [fingerprint],
        "exactly the pinned key, nothing else"
    );

    // And the fingerprint people are told to compare against is this one,
    // in gpg's spaced form.
    let spaced: String = fingerprint
        .as_bytes()
        .chunks(4)
        .map(|group| std::str::from_utf8(group).unwrap())
        .enumerate()
        .map(|(i, group)| match i {
            0 => group.to_string(),
            5 => format!("  {group}"),
            _ => format!(" {group}"),
        })
        .collect();
    for doc in ["SECURITY.md", "docs/user/security.md"] {
        let text = fs::read_to_string(repo().join(doc)).unwrap();
        assert!(
            text.contains(&spaced),
            "{doc} should publish the release key fingerprint {spaced}"
        );
    }
}

/// The shipped installer refuses a release its key did not sign, which is
/// every release a test can make.
#[test]
fn the_shipped_installer_refuses_a_release_the_release_key_did_not_sign() {
    let scratch = Scratch::new("shipped");
    let rel = release(&scratch, "r1", "0.1.0", false);
    let prefix = scratch.path("prefix");
    let output = run(
        &shipped_installer(),
        &scratch,
        &[
            "--from-dir",
            rel.dir.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(1), "{}", text(&output));
    assert!(
        text(&output).contains("is not signed by the OpenXterm release key"),
        "{}",
        text(&output)
    );
    assert!(!prefix.join("bin/openxterm").exists());
}

#[test]
fn without_a_release_key_the_installer_claims_integrity_only() {
    let scratch = Scratch::new("unanchored");
    let rel = release(&scratch, "r1", "0.1.0", false);
    let prefix = scratch.path("prefix");
    let args = [
        "--from-dir",
        rel.dir.to_str().unwrap(),
        "--prefix",
        prefix.to_str().unwrap(),
    ];
    // Signed, but this build has no key to check it against.
    let output = run(&scratch.unanchored_installer(), &scratch, &args, None);
    assert!(output.status.success(), "{}", text(&output));
    assert!(
        text(&output).contains("origin is not verified"),
        "{}",
        text(&output)
    );

    // Unsigned.
    unsign(&rel.dir);
    let prefix2 = scratch.path("prefix2");
    let output = run(
        &scratch.unanchored_installer(),
        &scratch,
        &[
            "--from-dir",
            rel.dir.to_str().unwrap(),
            "--prefix",
            prefix2.to_str().unwrap(),
        ],
        None,
    );
    assert!(output.status.success(), "{}", text(&output));
    let said = text(&output);
    assert!(
        said.contains("intact, not who made it") && said.contains("not signed"),
        "{said}"
    );
}

/// `openxterm --check-update` on a release installation hands over to the
/// installer copy beside it, rather than to cargo or git.
#[test]
fn the_app_updates_a_release_installation_through_its_installed_updater() {
    let scratch = Scratch::new("app");
    // A release whose binary is the real OpenXterm, so --check-update runs
    // this crate's code from inside the installed prefix.
    let dir = scratch.path("real");
    let stage = dir.join("stage/openxterm");
    fs::create_dir_all(stage.join("bin")).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_openxterm"), stage.join("bin/openxterm")).unwrap();
    fs::copy(scratch.installer(), stage.join("install.sh")).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let name = format!("openxterm-{version}-linux-x86_64.tar.gz");
    sh(
        &["tar", "-czf", &format!("../{name}"), "openxterm"],
        &dir.join("stage"),
    );
    write_checksum(&dir, &name);
    sign_dir(&dir, &name, &scratch.key());
    let rel = Release {
        tarball: dir.join(&name),
        dir,
    };
    let prefix = install(&scratch, &rel);

    let output = Command::new(prefix.join("bin/openxterm"))
        .arg("--check-update")
        .env("HOME", scratch.path("home"))
        .env("https_proxy", "http://127.0.0.1:9")
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .output()
        .unwrap();
    let said = text(&output);
    assert!(
        said.contains(&format!(
            "OpenXterm {version} installed from a release under {}",
            prefix.display()
        )),
        "{said}"
    );
    // The installer ran (and, with the network blocked, said so honestly).
    assert!(
        said.contains("openxterm install: could not reach"),
        "{said}"
    );
    assert_eq!(output.status.code(), Some(1), "{said}");
}

/// The window's Cancel sends SIGTERM to the installer's process group while
/// it is downloading or verifying. That must leave the installation as it was
/// and take the staging directory with it.
#[test]
fn a_cancelled_run_changes_nothing_and_leaves_no_staging_behind() {
    use std::os::unix::process::CommandExt;

    let scratch = Scratch::new("cancel");
    let old = release(&scratch, "r1", "0.1.0", false);
    let new = release(&scratch, "r2", "0.2.0", false);
    let prefix = install(&scratch, &old);

    // Verification hangs, as a slow download would: the test cancels it there.
    let fakes = scratch.path("fakes");
    fake_command(&fakes, "sha256sum", "sleep 30");
    let tmp = scratch.path("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let mut child = Command::new("bash")
        .arg(scratch.installer())
        .args([
            "--from-dir",
            new.dir.to_str().unwrap(),
            "--prefix",
            prefix.to_str().unwrap(),
        ])
        .env("HOME", scratch.path("home"))
        .env("TMPDIR", &tmp)
        .env(
            "PATH",
            format!("{}:{}", fakes.display(), std::env::var("PATH").unwrap()),
        )
        .stdout(std::process::Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    // Wait until it is verifying, with its staging directory made.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while fs::read_dir(&tmp).unwrap().next().is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "the installer never started staging"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    // SAFETY: kill(2) on the child's own process group.
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGTERM);
    }
    let status = child.wait().unwrap();
    assert!(!status.success());

    assert_eq!(installed_version(&prefix), "OpenXterm 0.1.0");
    assert_eq!(
        fs::read_dir(&tmp).unwrap().count(),
        0,
        "the staging directory should be removed on cancel"
    );
    no_leftovers(&prefix);
}

#[test]
fn no_published_release_is_not_reported_as_a_network_failure() {
    // Found in the release rehearsal: before the first release, GitHub
    // answers "latest" with a 404 (curl exit 22), and the installer said it
    // "could not reach" GitHub.
    let scratch = Scratch::new("no-release");
    for (case, script, says) in [
        (
            "http-404",
            "echo 'curl: (22) The requested URL returned error: 404' >&2; exit 22",
            "no OpenXterm release is published",
        ),
        (
            "offline",
            "echo 'curl: (6) Could not resolve host' >&2; exit 6",
            "could not reach",
        ),
    ] {
        let fakes = scratch.path(&format!("fakes-{case}"));
        fake_command(&fakes, "curl", script);
        let prefix = scratch.path(&format!("prefix-{case}"));
        let output = run(
            &scratch.installer(),
            &scratch,
            &["--prefix", prefix.to_str().unwrap()],
            Some(&fakes),
        );
        assert_eq!(output.status.code(), Some(1), "{case}: {}", text(&output));
        assert!(text(&output).contains(says), "{case}: {}", text(&output));
        assert!(!prefix.join("bin/openxterm").exists(), "{case}");
    }
}
