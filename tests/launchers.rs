//! Every external program the app spawns, and what may reach its argv.
//!
//! Tool discovery is injected as a literal list so these stay hermetic: they
//! assert on the argv built for a given available-tool set, never on what
//! happens to be installed on the machine running them.

use openxterm::launchers::{
    cargo_release_build_argv, git_fast_forward_argv, print_transcript_argv, split_command_line,
    xauth_list_argv,
};

#[test]
fn network_tool_argv_builds_validated_commands() {
    use openxterm::launchers::{network_tool_argv, NetworkTool};

    assert_eq!(
        network_tool_argv(NetworkTool::Ping, "files.internal", "").unwrap(),
        vec!["ping", "-c", "4", "-W", "2", "files.internal"]
    );
    assert_eq!(
        network_tool_argv(NetworkTool::PortCheck, "files.internal", "443").unwrap(),
        vec!["nc", "-vz", "-w", "3", "files.internal", "443"]
    );
    assert_eq!(
        network_tool_argv(NetworkTool::DnsLookup, "example.com", "").unwrap(),
        vec!["getent", "ahosts", "example.com"]
    );
}

#[test]
fn network_tool_argv_rejects_unsafe_targets_and_bad_ports() {
    use openxterm::launchers::{network_tool_argv, NetworkTool};

    let error = network_tool_argv(NetworkTool::Ping, "host; rm -rf /", "").unwrap_err();
    assert!(error.contains("may only contain"));

    let error = network_tool_argv(NetworkTool::PortCheck, "files.internal", "0").unwrap_err();
    assert!(error.contains("port must be"));

    let error = network_tool_argv(NetworkTool::Whois, "  ", "").unwrap_err();
    assert!(error.contains("required"));
}

#[test]
fn serial_console_argv_builds_helper_commands_and_validates_input() {
    use openxterm::launchers::serial_console_argv;

    assert_eq!(
        serial_console_argv("/dev/ttyUSB0", "9600", &["picocom", "screen"]).unwrap(),
        vec!["picocom", "-b", "9600", "/dev/ttyUSB0"]
    );
    assert_eq!(
        serial_console_argv("/dev/ttyACM0", "", &["minicom"]).unwrap(),
        vec!["minicom", "-b", "115200", "-D", "/dev/ttyACM0"]
    );
    assert_eq!(
        serial_console_argv("/dev/ttyS0", "57600", &["screen"]).unwrap(),
        vec!["screen", "/dev/ttyS0", "57600"]
    );

    assert!(serial_console_argv("ttyUSB0", "9600", &["picocom"]).is_err());
    assert!(serial_console_argv("/dev/../etc/passwd", "9600", &["picocom"]).is_err());
    assert!(serial_console_argv("/dev/tty USB0", "9600", &["picocom"]).is_err());
    assert!(serial_console_argv("/dev/ttyUSB0", "fast", &["picocom"]).is_err());
    assert!(serial_console_argv("/dev/ttyUSB0", "10", &["picocom"]).is_err());
    assert!(serial_console_argv("/dev/ttyUSB0", "9600", &[]).is_err());
}

#[test]
fn telnet_argv_defaults_the_port_and_rejects_unsafe_hosts() {
    use openxterm::launchers::telnet_argv;

    assert_eq!(
        telnet_argv("router1.lab", "").expect("default port"),
        vec!["telnet", "router1.lab", "23"]
    );
    assert_eq!(
        telnet_argv(" 10.0.0.9 ", "2323").expect("explicit port"),
        vec!["telnet", "10.0.0.9", "2323"]
    );

    // Option injection, shell syntax, and invalid ports are rejected
    // before any command is built.
    for (host, port) in [
        ("", ""),
        ("-badflag", ""),
        ("host;reboot", ""),
        ("host name", ""),
        ("router1.lab", "0"),
        ("router1.lab", "banana"),
        ("router1.lab", "70000"),
    ] {
        assert!(
            telnet_argv(host, port).is_err(),
            "expected rejection of host {host:?} port {port:?}"
        );
    }
}

#[test]
fn remote_desktop_argv_uses_installed_clients_and_validates_targets() {
    use openxterm::launchers::{rdp_client_argv, vnc_viewer_argv};

    // VNC: preferred client first, remmina fallback, clear error when
    // nothing is installed.
    assert_eq!(
        vnc_viewer_argv("host1:5901", &["vncviewer", "remmina"]).expect("vncviewer"),
        vec!["vncviewer", "host1:5901"]
    );
    assert_eq!(
        vnc_viewer_argv("10.0.0.5", &["remmina"]).expect("remmina"),
        vec!["remmina", "-c", "vnc://10.0.0.5"]
    );
    assert!(vnc_viewer_argv("host1", &[])
        .unwrap_err()
        .contains("install"));

    // RDP: xfreerdp with optional username, remmina URL form.
    assert_eq!(
        rdp_client_argv("ts.example.com:3390", "alice", &["xfreerdp"]).expect("xfreerdp"),
        vec!["xfreerdp", "/v:ts.example.com:3390", "/u:alice"]
    );
    assert_eq!(
        rdp_client_argv("ts.example.com", "", &["xfreerdp"]).expect("xfreerdp no user"),
        vec!["xfreerdp", "/v:ts.example.com"]
    );
    assert_eq!(
        rdp_client_argv("host2", "bob", &["remmina"]).expect("remmina"),
        vec!["remmina", "-c", "rdp://bob@host2"]
    );

    // Targets are strictly validated: no option injection, no shell
    // metacharacters, numeric port only, host required.
    for bad in [
        "",
        "-badflag",
        "host;rm -rf /",
        "host:port",
        "host:59 01",
        ":5901",
    ] {
        assert!(
            vnc_viewer_argv(bad, &["vncviewer"]).is_err(),
            "expected rejection of {bad:?}"
        );
    }
    // Usernames cannot smuggle URL/option syntax.
    for bad_user in ["-fake", "a@b", "u:p", "dom/x"] {
        assert!(
            rdp_client_argv("host", bad_user, &["remmina"]).is_err(),
            "expected rejection of username {bad_user:?}"
        );
    }
}

#[test]
fn rlogin_argv_adds_optional_username_and_rejects_injection() {
    use openxterm::launchers::rlogin_argv;

    assert_eq!(
        rlogin_argv("host1", "").expect("no user"),
        vec!["rlogin", "host1"]
    );
    assert_eq!(
        rlogin_argv(" 10.0.0.7 ", "admin").expect("with user"),
        vec!["rlogin", "10.0.0.7", "-l", "admin"]
    );

    // Host and username cannot smuggle options or shell/URL syntax.
    for host in ["", "-froma", "h;rm", "h ost"] {
        assert!(
            rlogin_argv(host, "").is_err(),
            "expected rejection of host {host:?}"
        );
    }
    for user in ["-oProxyCommand=x", "a@b", "a b", "a/b"] {
        assert!(
            rlogin_argv("host1", user).is_err(),
            "expected rejection of user {user:?}"
        );
    }
}

#[test]
fn raw_socket_argv_requires_a_valid_port() {
    use openxterm::launchers::raw_socket_argv;

    assert_eq!(
        raw_socket_argv("example.com", "9000").expect("valid"),
        vec!["nc", "example.com", "9000"]
    );

    // Port is mandatory for a raw socket, must be numeric and in range,
    // and the host is validated the same way as telnet/rlogin.
    for (host, port) in [
        ("example.com", ""),
        ("example.com", "0"),
        ("example.com", "70000"),
        ("example.com", "abc"),
        ("-bad", "9000"),
        ("h;rm", "9000"),
    ] {
        assert!(
            raw_socket_argv(host, port).is_err(),
            "expected rejection of host {host:?} port {port:?}"
        );
    }
}

#[test]
fn editor_argv_splits_command_and_passes_path_as_one_arg() {
    use openxterm::launchers::editor_argv;
    use std::path::Path;

    let path = Path::new("/tmp/has space/file.conf");
    // Multi-word editor commands split into separate argv elements; the
    // path is always the final, single element.
    assert_eq!(
        editor_argv("code --wait", path),
        vec!["code", "--wait", "/tmp/has space/file.conf"]
    );
    // A blank editor falls back to an installed editor (or vi) plus path.
    let fallback = editor_argv("   ", path);
    assert_eq!(fallback.len(), 2);
    assert_eq!(fallback[1], "/tmp/has space/file.conf");
    assert!(["nano", "vi"].contains(&fallback[0].as_str()));
}

#[test]
fn split_command_line_handles_quotes_and_rejects_unbalanced_ones() {
    assert_eq!(
        split_command_line("/bin/bash -l").expect("simple"),
        vec!["/bin/bash".to_string(), "-l".to_string()]
    );
    // A saved program path may contain spaces.
    assert_eq!(
        split_command_line("\"/opt/my tools/shell\" --fast").expect("quoted"),
        vec!["/opt/my tools/shell".to_string(), "--fast".to_string()]
    );
    assert_eq!(
        split_command_line("sh -c 'echo hi'").expect("single quotes"),
        vec!["sh".to_string(), "-c".to_string(), "echo hi".to_string()]
    );
    // Runs of whitespace collapse rather than producing empty arguments.
    assert_eq!(
        split_command_line("  zsh   -i  ").expect("padded"),
        vec!["zsh".to_string(), "-i".to_string()]
    );
    // An explicitly empty quoted argument is preserved.
    assert_eq!(
        split_command_line("prog \"\"").expect("empty arg"),
        vec!["prog".to_string(), String::new()]
    );

    assert!(split_command_line("sh -c 'oops").is_err());
    assert!(split_command_line("   ").is_err());
    assert!(split_command_line("").is_err());
}

#[test]
fn split_command_line_does_not_interpret_shell_metacharacters() {
    // The argv is executed directly, so a semicolon or a variable is just
    // text handed to the program - never a second command run by OpenXterm.
    assert_eq!(
        split_command_line("sh -c 'echo $HOME; id'").expect("split"),
        vec![
            "sh".to_string(),
            "-c".to_string(),
            "echo $HOME; id".to_string(),
        ]
    );
    assert_eq!(
        split_command_line("echo a;rm -rf /").expect("split"),
        vec![
            "echo".to_string(),
            "a;rm".to_string(),
            "-rf".to_string(),
            "/".to_string()
        ]
    );
}

#[test]
fn printing_needs_an_installed_tool_and_never_takes_the_text_as_an_argument() {
    // The transcript goes to the child's stdin, so the argv is the tool alone.
    assert_eq!(
        print_transcript_argv(&["lpr", "lp"]).expect("lpr"),
        vec!["lpr"]
    );
    assert_eq!(print_transcript_argv(&["lp"]).expect("lp"), vec!["lp"]);

    let error = print_transcript_argv(&[]).expect_err("no printing tool");
    assert!(error.contains("lpr"), "{error}");
    assert!(error.contains("lp"), "{error}");
}

#[test]
fn the_fixed_argv_carry_their_safety_flags() {
    // Nothing user-controlled reaches these, so the property worth pinning is
    // the flags: --ff-only refuses a diverged checkout rather than merging,
    // and --locked refuses to change Cargo.lock rather than resolving a
    // different dependency graph than the one that was reviewed.
    assert_eq!(xauth_list_argv(), vec!["xauth", "list"]);
    assert_eq!(git_fast_forward_argv(), vec!["git", "pull", "--ff-only"]);
    assert_eq!(
        cargo_release_build_argv(),
        vec!["cargo", "build", "--release", "--locked"]
    );
}

/// FreeRDP 3 renamed its clients; with only those installed an RDP session
/// still launches, with FreeRDP 2's arguments.
#[test]
fn freerdp3_clients_launch_rdp_sessions() {
    use openxterm::launchers::rdp_client_argv;

    assert_eq!(
        rdp_client_argv("ts.example.com", "alice", &["xfreerdp3"]).unwrap(),
        vec!["xfreerdp3", "/v:ts.example.com", "/u:alice"]
    );
    assert_eq!(
        rdp_client_argv("ts.example.com", "", &["sdl-freerdp3"]).unwrap(),
        vec!["sdl-freerdp3", "/v:ts.example.com"]
    );
}

#[test]
fn tigervnc_and_gvnc_viewers_launch_vnc_sessions() {
    use openxterm::launchers::vnc_viewer_argv;

    assert_eq!(
        vnc_viewer_argv("host1:5901", &["xtigervncviewer"]).unwrap(),
        vec!["xtigervncviewer", "host1:5901"]
    );
    assert_eq!(
        vnc_viewer_argv("host1:1", &["gvncviewer"]).unwrap(),
        vec!["gvncviewer", "host1:1"]
    );
}

#[test]
fn diff_argv_labels_both_sides_and_ends_options_before_the_paths() {
    use openxterm::launchers::diff_argv;
    let argv = diff_argv(
        "server: /etc/a b",
        std::path::Path::new("/tmp/-old"),
        "yours",
        std::path::Path::new("/tmp/new"),
    );
    assert_eq!(argv[0], "diff");
    let dashes = argv.iter().position(|arg| arg == "--").expect("--");
    assert_eq!(&argv[dashes + 1..], ["/tmp/-old", "/tmp/new"]);
    assert!(argv
        .windows(2)
        .any(|w| w == ["--label", "server: /etc/a b"]));
    assert!(argv.windows(2).any(|w| w == ["--label", "yours"]));
}

#[test]
fn the_desktop_animation_setting_is_asked_of_gsettings() {
    use openxterm::launchers::desktop_animations_argv;
    assert_eq!(
        desktop_animations_argv(),
        [
            "gsettings",
            "get",
            "org.gnome.desktop.interface",
            "enable-animations"
        ]
    );
}

/// A network tool whose program is missing names the program and its package,
/// instead of failing the terminal spawn and reporting the fallback's error.
#[test]
fn a_missing_network_tool_names_the_program_and_package() {
    use openxterm::launchers::{missing_network_tool, program_on_path};
    let dir = std::env::temp_dir().join(format!("openxterm-path-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ping"), b"").unwrap();
    let path = std::env::join_paths([&dir]).unwrap();
    let argv = |program: &str| vec![program.to_string(), "example.org".to_string()];

    assert!(program_on_path("ping", Some(&path)));
    assert_eq!(missing_network_tool(&argv("ping"), Some(&path)), None);

    let message = missing_network_tool(&argv("whois"), Some(&path)).expect("whois missing");
    assert!(message.contains("`whois` is not installed"), "{message}");
    assert!(message.contains("apt install whois"), "{message}");

    let message = missing_network_tool(&argv("tracepath"), None).expect("no PATH at all");
    assert!(message.contains("iputils-tracepath"), "{message}");

    let message = missing_network_tool(&argv("mystery"), Some(&path)).expect("unknown");
    assert_eq!(message, "`mystery` is not installed or not on PATH.");

    // An absolute program is left to the spawn to report.
    assert_eq!(
        missing_network_tool(&argv("/opt/bin/whois"), Some(&path)),
        None
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
