use openxterm::mobaxterm_import::parse_mobaxterm_sessions;
use openxterm::sessions::{AuthMethod, SessionKind};

/// The shape MobaXterm's own "Export sessions" writes: one `[Bookmarks_N]`
/// section per folder, `SubRep` naming the folder with backslashes, and a
/// session line of seven `#`-separated sections. This SSH line has the same
/// 26 connection fields, in the same places, as a real 2023 export.
const EXPORT: &str = "[Bookmarks]\r
SubRep=\r
ImgNum=42\r
web01=#109#0%web01.example.com%22%deploy%%-1%-1%%%%%0%0%0%%%-1%0%0%0%%1080%%0%0%1#MobaFont%10%0%0%-1%15%236,236,236%30,30,30%180,180,192%0%-1%0%%xterm%-1%0%_Std_Colors_0_%80%24%0%1%-1%<none>%%0%0%-1#0# #-1\r
\r
[Bookmarks_1]\r
SubRep=Datacenter\\Racks\r
ImgNum=41\r
switch01=#98#1%10.0.0.2%2323%admin%%2#MobaFont#0# #-1\r
console=#131#8%%115200%3%0%0%1%2%/dev/ttyUSB0#MobaFont#0# #-1\r
\r
[SharedSettings]\r
FolderName=ignored\r
";

#[test]
fn imports_an_ssh_session_with_its_host_port_and_user() {
    let import = parse_mobaxterm_sessions(EXPORT, "me");
    let web = import
        .profiles
        .iter()
        .find(|profile| profile.name == "web01")
        .expect("web01 imported");

    assert_eq!(web.kind, SessionKind::Ssh);
    assert_eq!(web.host, "web01.example.com");
    assert_eq!(web.port, 22);
    assert_eq!(web.username, "deploy");
    assert_eq!(web.folder, None, "the root folder is no folder");
    assert!(
        web.compression,
        "field 7 is -1, which MobaXterm writes for on"
    );
}

/// MobaXterm turns X11 forwarding on for every new session because it ships
/// its own X server. Importing that would quietly widen what every imported
/// host can reach on this display, so it is left off.
#[test]
fn x11_forwarding_is_not_carried_over() {
    let import = parse_mobaxterm_sessions(EXPORT, "me");
    let web = &import.profiles[0];

    assert_eq!(web.x11_forwarding, None);
}

#[test]
fn nested_folders_keep_their_path_with_forward_slashes() {
    let import = parse_mobaxterm_sessions(EXPORT, "me");
    let switch = import
        .profiles
        .iter()
        .find(|profile| profile.name == "switch01")
        .expect("switch01 imported");

    assert_eq!(switch.folder.as_deref(), Some("Datacenter/Racks"));
    assert_eq!(switch.kind, SessionKind::Telnet);
    assert_eq!(switch.port, 2323);
}

#[test]
fn imports_a_serial_console_from_its_own_fields() {
    let import = parse_mobaxterm_sessions(EXPORT, "me");
    let console = import
        .profiles
        .iter()
        .find(|profile| profile.name == "console")
        .expect("console imported");

    assert_eq!(console.kind, SessionKind::Serial);
    assert_eq!(console.device.as_deref(), Some("/dev/ttyUSB0"));
    assert_eq!(console.baud, Some(115_200));
}

/// The icon is a user choice in MobaXterm's session editor; the type is the
/// first connection field. A Telnet session someone gave the SSH icon is
/// still Telnet.
#[test]
fn the_type_comes_from_the_connection_fields_not_the_icon() {
    let text = "[Bookmarks]\nSubRep=\nodd-icon=#109#1%router%23%%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.profiles[0].kind, SessionKind::Telnet);
}

#[test]
fn falls_back_to_the_default_icon_when_the_type_field_is_missing() {
    let text = "[Bookmarks]\nSubRep=\nold=#140#%files.example.com%22%deploy#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.profiles[0].kind, SessionKind::Sftp);
}

#[test]
fn a_private_key_makes_the_session_use_it() {
    let text = "[Bookmarks]\nSubRep=\nkeyed=#109#0%host%22%ops%%0%0%%%%%0%0%0%/home/ops/.ssh/id_ed25519%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");
    let keyed = &import.profiles[0];

    assert_eq!(keyed.auth_method, AuthMethod::IdentityFile);
    assert_eq!(
        keyed.identity_file.as_deref(),
        Some("/home/ops/.ssh/id_ed25519")
    );
}

#[test]
fn an_ssh_gateway_becomes_a_jump_host() {
    // Fields 9-11 are the gateway's host, port and login.
    let text = "[Bookmarks]\nSubRep=\ninner=#109#0%10.1.2.3%22%app%%0%0%%bastion.example.com%2222%jump%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");
    let jump = import.profiles[0].jump_host.as_deref().expect("jump host");

    assert_eq!(jump.host, "bastion.example.com");
    assert_eq!(jump.port, 2222);
    assert_eq!(jump.username, "jump");
}

#[test]
fn a_missing_username_falls_back_to_the_local_one() {
    let text = "[Bookmarks]\nSubRep=\nprompted=#109#0%host%22%%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.profiles[0].username, "me");
}

#[test]
fn escaped_percent_and_hash_are_decoded() {
    let text = "[Bookmarks]\nSubRep=\nescaped=#109#0%host%22%user__POURCENT__1__DIEZE__2%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.profiles[0].username, "user%1#2");
}

/// The session editor writes a single space before the first `#`; exports
/// seen so far leave it empty. Both are the same session.
#[test]
fn a_space_before_the_first_hash_is_accepted() {
    let text = "[Bookmarks]\nSubRep=\nspaced= #109#0%host%22%user%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.profiles.len(), 1);
}

#[test]
fn sessions_with_no_linux_equivalent_are_reported_not_dropped_silently() {
    let text = "[Bookmarks]\nSubRep=\n\
        wsl=#151#14%Ubuntu%%%#MobaFont#0# #-1\n\
        cmd=#97#10%Cmd%%#MobaFont#0# #-1\n\
        ftp=#130#6%ftp.example.com%21%anon%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert!(import.profiles.is_empty());
    let names: Vec<&str> = import
        .skipped
        .iter()
        .map(|skip| skip.name.as_str())
        .collect();
    assert_eq!(names, ["wsl", "cmd", "ftp"]);
    assert!(import.skipped[0].reason.contains("WSL"));
    assert!(import.skipped[2].reason.contains("FTP"));
}

#[test]
fn rdp_and_vnc_sessions_are_imported_as_launchers() {
    let text = "[Bookmarks]\nSubRep=\n\
        desk=#91#4%win.example.com%3389%alice%#MobaFont#0# #-1\n\
        screen=#128#5%10.0.0.9%5901%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.profiles[0].kind, SessionKind::Rdp);
    assert_eq!(import.profiles[0].port, 3389);
    assert_eq!(import.profiles[1].kind, SessionKind::Vnc);
    assert_eq!(import.profiles[1].port, 5901);
}

#[test]
fn lines_that_are_not_sessions_are_reported() {
    let text = "[Bookmarks]\nSubRep=\nbroken=not a session line\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert!(import.profiles.is_empty());
    assert_eq!(import.skipped[0].name, "broken");
}

/// A full `MobaXterm.ini` has dozens of other sections; only bookmark
/// sections hold sessions.
#[test]
fn only_bookmark_sections_are_read() {
    let text = "[Misc]\nweb01=#109#0%should-not-import%22%x%\n[Bookmarks]\nSubRep=\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert!(import.profiles.is_empty());
    assert!(import.skipped.is_empty());
}

#[test]
fn an_ssh_sessions_command_on_connect_comes_across() {
    // Field 8 is "Execute command", field 12 "Do not exit after command ends".
    let text = "[Bookmarks]\nSubRep=\nlogs=#109#0%host%22%ops%%0%0%tail -f /var/log/syslog%%%%-1%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");
    let logs = &import.profiles[0];

    assert_eq!(logs.command.as_deref(), Some("tail -f /var/log/syslog"));
    assert!(logs.keep_shell_after_command);
}

/// `[name]` in the user field points at a MobaXterm saved credential; the
/// brackets were being sent to ssh as part of the login name.
#[test]
fn a_saved_credential_reference_takes_the_credentials_username() {
    let ini = "[Credentials]\nops=deploy:ENCRYPTEDPASSWORDBLOB\n\
               [Bookmarks]\nSubRep=\nweb=#109#0%web%22%[ops]%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(ini, "me");

    assert_eq!(import.profiles[0].username, "deploy");
    assert!(import.unresolved_credentials.is_empty());
}

#[test]
fn an_unknown_credential_falls_back_to_the_local_user_and_is_reported() {
    let text = "[Bookmarks]\nSubRep=\nweb=#109#0%web%22%[Lab admin]%#MobaFont#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.profiles[0].username, "me");
    assert_eq!(
        import.unresolved_credentials,
        vec![("web".to_string(), "Lab admin".to_string())]
    );
}

const GREEN_ON_BLACK: &str = "[Bookmarks]\nSubRep=\n\
    a=#109#0%a%22%u%#MobaFont%10%0%0%-1%15%0,255,0%0,0,0%0,128,0%0%-1%0%%xterm#0# #-1\n\
    b=#109#0%b%22%u%#MobaFont%10%0%0%-1%15%0,255,0%0,0,0%0,128,0%0%-1%0%%xterm#0# #-1\n\
    plain=#109#0%c%22%u%#MobaFont%10%0%0%-1%15%236,236,236%30,30,30%180,180,192%0%-1%0%%xterm#0# #-1\n";

/// Sessions someone gave a look of their own keep it; one look shared by
/// several sessions becomes one profile.
#[test]
fn a_changed_terminal_look_becomes_one_shared_profile() {
    let import = parse_mobaxterm_sessions(GREEN_ON_BLACK, "me");

    assert_eq!(import.looks.len(), 1);
    let look = &import.looks[0];
    assert_eq!(look.name, "MobaXterm #00ff00 on #000000");
    assert_eq!(look.foreground, [0, 255, 0]);
    assert_eq!(look.background, [0, 0, 0]);
    assert_eq!(look.font_size, None, "10 pt is MobaXterm's default size");
    assert_eq!(
        import.profiles[0].terminal_profile.as_deref(),
        Some(look.name.as_str())
    );
    assert_eq!(
        import.profiles[1].terminal_profile.as_deref(),
        Some(look.name.as_str())
    );
}

/// MobaXterm's own default look is not a choice the user made; those
/// sessions keep OpenXterm's appearance.
#[test]
fn the_default_mobaxterm_look_is_not_carried_over() {
    let import = parse_mobaxterm_sessions(GREEN_ON_BLACK, "me");

    assert_eq!(import.profiles[2].terminal_profile, None);
}

#[test]
fn a_changed_font_size_is_scaled_to_openxterm_sizes() {
    let text = "[Bookmarks]\nSubRep=\n\
        big=#109#0%h%22%u%#MobaFont%14%0%0%-1%15%236,236,236%30,30,30%180,180,192#0# #-1\n";
    let import = parse_mobaxterm_sessions(text, "me");

    assert_eq!(import.looks[0].font_size, Some(20.0));
    assert_eq!(import.looks[0].name, "MobaXterm #ececec on #1e1e1e, 14 pt");
}

#[test]
fn a_bare_terminal_section_is_no_look() {
    let import = parse_mobaxterm_sessions(
        "[Bookmarks]\nSubRep=\nx=#109#0%h%22%u%#MobaFont#0# #-1\n",
        "me",
    );

    assert!(import.looks.is_empty());
    assert_eq!(import.profiles[0].terminal_profile, None);
}
