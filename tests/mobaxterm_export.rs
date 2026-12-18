use openxterm::mobaxterm_export::export_mobaxterm_sessions;
use openxterm::mobaxterm_import::parse_mobaxterm_sessions;
use openxterm::sessions::{AuthMethod, SessionKind, SessionProfile, X11ForwardingMode};

/// A session line taken from a real MobaXterm export (see the import tests).
const REAL_SSH_LINE: &str = "web01=#109#0%web01.example.com%22%deploy%%-1%-1%%%%%0%0%0%%%-1%0%0%0%%1080%%0%0%1#MobaFont%10%0%0%-1%15%236,236,236%30,30,30%180,180,192%0%-1%0%%xterm%-1%0%_Std_Colors_0_%80%24%0%1%-1%<none>%%0%0%-1#0# #-1";

fn ssh(name: &str) -> SessionProfile {
    SessionProfile::ssh(name, "host.example.com", "ops")
}

/// The same settings MobaXterm saved produce the line MobaXterm wrote,
/// byte for byte, so MobaXterm reads it back as its own.
#[test]
fn an_ssh_session_is_written_exactly_as_mobaxterm_writes_it() {
    let mut web = SessionProfile::ssh("web01", "web01.example.com", "deploy");
    web.compression = true;
    web.x11_forwarding = Some(X11ForwardingMode::Untrusted);

    let export = export_mobaxterm_sessions(&[web]);

    assert!(
        export.text.lines().any(|line| line == REAL_SSH_LINE),
        "{}",
        export.text
    );
}

#[test]
fn the_file_has_windows_line_endings_and_a_root_section() {
    let export = export_mobaxterm_sessions(&[ssh("a")]);

    assert!(export
        .text
        .starts_with("[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\n"));
    assert!(!export.text.replace("\r\n", "").contains('\n'));
}

#[test]
fn every_kind_mobaxterm_has_comes_back_through_the_importer() {
    let mut keyed = SessionProfile::ssh("keyed", "10.1.2.3", "app");
    keyed.auth_method = AuthMethod::IdentityFile;
    keyed.identity_file = Some("/home/ops/.ssh/id_ed25519".into());
    keyed.command = Some("tail -f /var/log/syslog".into());
    keyed.keep_shell_after_command = true;
    let mut jump = SessionProfile::ssh("bastion", "bastion.example.com", "jump");
    jump.port = 2222;
    keyed.jump_host = Some(Box::new(jump));

    let mut telnet = ssh("switch");
    telnet.kind = SessionKind::Telnet;
    telnet.port = 2323;
    let mut console = SessionProfile {
        name: "console".into(),
        kind: SessionKind::Serial,
        device: Some("/dev/ttyUSB0".into()),
        baud: Some(115_200),
        ..SessionProfile::default()
    };
    console.normalize_for_kind();
    let mut desk = ssh("desk");
    desk.kind = SessionKind::Rdp;
    desk.port = 3389;
    let mut screen = ssh("screen");
    screen.kind = SessionKind::Vnc;
    screen.port = 5901;
    let mut files = ssh("files");
    files.kind = SessionKind::Sftp;

    let originals = vec![keyed, telnet, console, desk, screen, files];
    let export = export_mobaxterm_sessions(&originals);
    let back = parse_mobaxterm_sessions(&export.text, "nobody");

    assert!(back.skipped.is_empty(), "{:?}", back.skipped);
    assert_eq!(back.profiles.len(), originals.len());
    for (original, imported) in originals.iter().zip(&back.profiles) {
        assert_eq!(imported.name, original.name);
        assert_eq!(imported.kind, original.kind, "{}", original.name);
        assert_eq!(imported.host, original.host, "{}", original.name);
        if original.kind.is_networked() {
            assert_eq!(imported.port, original.port, "{}", original.name);
        }
    }
    let keyed = &back.profiles[0];
    assert_eq!(
        keyed.identity_file.as_deref(),
        Some("/home/ops/.ssh/id_ed25519")
    );
    assert_eq!(keyed.command.as_deref(), Some("tail -f /var/log/syslog"));
    assert!(keyed.keep_shell_after_command);
    let jump = keyed.jump_host.as_deref().expect("jump host");
    assert_eq!(
        (jump.host.as_str(), jump.port),
        ("bastion.example.com", 2222)
    );
    assert_eq!(back.profiles[2].baud, Some(115_200));
    assert_eq!(back.profiles[2].device.as_deref(), Some("/dev/ttyUSB0"));
}

#[test]
fn folders_become_sections_with_their_parents() {
    let mut rack = ssh("rack1");
    rack.folder = Some("Datacenter/Racks".into());

    let export = export_mobaxterm_sessions(&[ssh("top"), rack]);

    assert!(export
        .text
        .contains("[Bookmarks_1]\r\nSubRep=Datacenter\r\n"));
    assert!(export
        .text
        .contains("[Bookmarks_2]\r\nSubRep=Datacenter\\Racks\r\n"));
    let back = parse_mobaxterm_sessions(&export.text, "me");
    assert_eq!(back.profiles[1].folder.as_deref(), Some("Datacenter/Racks"));
}

#[test]
fn separators_inside_a_field_are_escaped() {
    let mut odd = ssh("odd");
    odd.command = Some("echo 100% # done".into());

    let export = export_mobaxterm_sessions(&[odd]);

    assert!(export.text.contains("echo 100__POURCENT__ __DIEZE__ done"));
    let back = parse_mobaxterm_sessions(&export.text, "me");
    assert_eq!(
        back.profiles[0].command.as_deref(),
        Some("echo 100% # done")
    );
}

#[test]
fn sessions_mobaxterm_cannot_hold_are_reported() {
    let local = SessionProfile {
        name: "shell".into(),
        kind: SessionKind::Local,
        ..SessionProfile::default()
    };
    let bad_name = ssh("a=b");

    let export = export_mobaxterm_sessions(&[local, bad_name, ssh("fine")]);

    assert_eq!(export.exported, 1);
    let names: Vec<&str> = export.skipped.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["shell", "a=b"]);
}

/// MobaXterm turns X11 on for new sessions; an exported session keeps the
/// choice it had here.
#[test]
fn x11_off_is_written_as_off() {
    let export = export_mobaxterm_sessions(&[ssh("plain")]);

    assert!(
        export.text.contains("#0%host.example.com%22%ops%%0%0%"),
        "{}",
        export.text
    );
}
