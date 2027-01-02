#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn verify(path: impl AsRef<std::path::Path>) -> Output {
    Command::new("bash")
        .arg(format!(
            "{}/packaging/verify-x86_64.sh",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(path.as_ref())
        .output()
        .expect("run architecture verifier")
}

fn write_i386_elf(path: &std::path::Path) {
    let mut elf = vec![0_u8; 52];
    elf[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    elf[16..18].copy_from_slice(&2_u16.to_le_bytes());
    elf[18..20].copy_from_slice(&3_u16.to_le_bytes());
    elf[20..24].copy_from_slice(&1_u32.to_le_bytes());
    elf[40..42].copy_from_slice(&52_u16.to_le_bytes());
    fs::write(path, elf).expect("write i386 ELF fixture");
}

fn write_elf32_x86_64(path: &std::path::Path) {
    let mut elf = vec![0_u8; 52];
    elf[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    elf[16..18].copy_from_slice(&2_u16.to_le_bytes());
    elf[18..20].copy_from_slice(&62_u16.to_le_bytes());
    elf[20..24].copy_from_slice(&1_u32.to_le_bytes());
    elf[40..42].copy_from_slice(&52_u16.to_le_bytes());
    fs::write(path, elf).expect("write ELF32 x86-64 fixture");
}

fn write_big_endian_elf64_x86_64(path: &std::path::Path) {
    let mut elf = vec![0_u8; 64];
    elf[..7].copy_from_slice(b"\x7fELF\x02\x02\x01");
    elf[16..18].copy_from_slice(&2_u16.to_be_bytes());
    elf[18..20].copy_from_slice(&62_u16.to_be_bytes());
    elf[20..24].copy_from_slice(&1_u32.to_be_bytes());
    elf[52..54].copy_from_slice(&64_u16.to_be_bytes());
    fs::write(path, elf).expect("write big-endian ELF64 x86-64 fixture");
}

fn write_elf64_x86_64(path: &std::path::Path) {
    let mut elf = vec![0_u8; 64];
    elf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    elf[16..18].copy_from_slice(&2_u16.to_le_bytes());
    elf[18..20].copy_from_slice(&62_u16.to_le_bytes());
    elf[20..24].copy_from_slice(&1_u32.to_le_bytes());
    elf[52..54].copy_from_slice(&64_u16.to_le_bytes());
    fs::write(path, elf).expect("write ELF64 x86-64 fixture");
}

fn fake_cargo_path(root: &std::path::Path) -> String {
    let fake_bin = root.join("bin");
    fs::create_dir_all(&fake_bin).expect("create fake bin directory");
    let fake_cargo = fake_bin.join("cargo");
    fs::write(
        &fake_cargo,
        "#!/bin/sh\nset -eu\ncase \" $* \" in\n  *\" --target x86_64-unknown-linux-gnu \"*) ;;\n  *) printf 'missing required Rust target\\n' >&2; exit 98 ;;\nesac\nmkdir -p \"$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release\"\ncp \"$OPENXTERM_TEST_FAKE_BINARY\" \"$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/openxterm\"\nchmod 0755 \"$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/openxterm\"\n",
    )
    .expect("write fake cargo");
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755))
        .expect("make fake cargo executable");
    format!(
        "{}:{}",
        fake_bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

#[test]
fn architecture_verifier_accepts_elf64_x86_64() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("openxterm-elf64-x86-64-{unique}"));
    write_elf64_x86_64(&path);

    let output = verify(&path);

    assert!(
        output.status.success(),
        "ELF64 x86_64 should pass\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    fs::remove_file(path).expect("remove ELF64 x86-64 fixture");
}

#[test]
fn architecture_verifier_rejects_an_i386_elf() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("openxterm-i386-fixture-{unique}"));
    write_i386_elf(&path);

    let output = verify(&path);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "i386 ELF must be rejected");
    assert!(
        stderr.contains("unsupported executable architecture") && stderr.contains("Intel 80386"),
        "{stderr}"
    );

    fs::remove_file(path).expect("remove i386 ELF fixture");
}

#[test]
fn architecture_verifier_rejects_elf32_with_an_x86_64_machine_field() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("openxterm-elf32-x86-64-{unique}"));
    write_elf32_x86_64(&path);

    let output = verify(&path);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "ELF32 x86-64 must be rejected");
    assert!(stderr.contains("ELF32"), "{stderr}");

    fs::remove_file(path).expect("remove ELF32 x86-64 fixture");
}

#[test]
fn architecture_verifier_rejects_big_endian_elf64_x86_64() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("openxterm-big-endian-x86-64-{unique}"));
    write_big_endian_elf64_x86_64(&path);

    let output = verify(&path);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "big-endian ELF must be rejected");
    assert!(stderr.contains("big endian"), "{stderr}");

    fs::remove_file(path).expect("remove big-endian ELF fixture");
}

#[test]
fn tarball_packaging_rejects_a_mislabeled_i386_executable() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("openxterm-tarball-i386-{unique}"));
    let fixture = root.join("openxterm-i386");
    fs::create_dir_all(&root).expect("create fixture directory");
    write_i386_elf(&fixture);
    let path = fake_cargo_path(&root);

    let output = Command::new("bash")
        .arg(format!(
            "{}/packaging/tarball/build.sh",
            env!("CARGO_MANIFEST_DIR")
        ))
        .env("PATH", path)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("OPENXTERM_TEST_FAKE_BINARY", &fixture)
        .env("OPENXTERM_PACKAGE_OUT_DIR", root.join("out"))
        .output()
        .expect("run tarball packaging script");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !output.status.success(),
        "mislabeled i386 artifact must fail"
    );
    assert!(
        stderr.contains("unsupported executable architecture") && stderr.contains("Intel 80386"),
        "{stderr}"
    );
    let artifact = root.join("out").join(format!(
        "openxterm-{}-linux-x86_64.tar.gz",
        env!("CARGO_PKG_VERSION")
    ));
    assert!(!artifact.exists(), "rejected tarball must not be emitted");
    assert!(
        !artifact.with_extension("gz.sha256").exists(),
        "rejected tarball checksum must not be emitted"
    );

    fs::remove_dir_all(root).expect("remove tarball architecture fixture");
}

#[test]
fn deb_packaging_rejects_a_mislabeled_i386_executable() {
    if Command::new("dpkg-deb").arg("--version").output().is_err() {
        eprintln!("skipping: dpkg-deb unavailable");
        return;
    }
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("openxterm-deb-i386-{unique}"));
    let fixture = root.join("openxterm-i386");
    fs::create_dir_all(&root).expect("create fixture directory");
    write_i386_elf(&fixture);
    let path = fake_cargo_path(&root);
    let out_dir = root.join("out");
    let artifact = out_dir.join(format!("openxterm_{}_amd64.deb", env!("CARGO_PKG_VERSION")));
    fs::create_dir_all(&out_dir).expect("create Debian output directory");
    fs::write(&artifact, b"stale package").expect("write stale Debian package");
    fs::write(artifact.with_extension("deb.sha256"), b"stale checksum")
        .expect("write stale Debian checksum");

    let output = Command::new("bash")
        .arg(format!(
            "{}/packaging/deb/build.sh",
            env!("CARGO_MANIFEST_DIR")
        ))
        .env("PATH", path)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("OPENXTERM_TEST_FAKE_BINARY", &fixture)
        .env("OPENXTERM_PACKAGE_OUT_DIR", &out_dir)
        .output()
        .expect("run Debian packaging script");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !output.status.success(),
        "mislabeled i386 package must fail"
    );
    assert!(
        stderr.contains("unsupported executable architecture") && stderr.contains("Intel 80386"),
        "{stderr}"
    );
    assert!(
        !artifact.exists(),
        "rejected Debian package must not be emitted"
    );
    assert!(
        !artifact.with_extension("deb.sha256").exists(),
        "rejected Debian checksum must not be emitted"
    );

    fs::remove_dir_all(root).expect("remove Debian architecture fixture");
}
