//! Every external program OpenXterm spawns, and the validation that decides
//! what may reach its argv.
//!
//! Grouped by *what it spawns* rather than by which screen asks for it, so the
//! whole set of process constructions can be audited in one read. `ssh` and
//! `sftp` have their own adapters (`crate::ssh`, `crate::sftp`); everything
//! else the app launches is here: network diagnostics, serial consoles, the
//! cleartext legacy clients, remote-desktop viewers, the local editor, and a
//! saved local command.
//!
//! Two rules hold throughout, and the MVP requires both (see
//! `docs/product/mvp-scope.md`, Secure Storage and Security Behavior):
//!
//! 1. **Structured argv, never a shell string.** Every function returns a
//!    `Vec<String>` that is handed to `Command` directly. Nothing here builds a
//!    string for a shell to parse, so metacharacters in user input are inert
//!    rather than escaped-and-hoped-for. `split_command_line` is the one
//!    function that reads shell-*like* syntax, and it deliberately implements
//!    only quoting -- no globbing, no expansion, no pipelines.
//! 2. **Hosts and targets are validated, not escaped.** A hostname may not
//!    start with `-`, so it can never be read as an option by the program being
//!    launched, and the permitted character set is an allowlist. The cleartext
//!    protocols (telnet, rlogin, raw socket) get the strictest form, because
//!    they are offered only behind an explicit insecure-protocol warning.
//!
//! Tool discovery is injectable: the `available_*_tools` functions read `$PATH`,
//! and the builders take the resulting list as a parameter. Tests pass a literal
//! list and stay hermetic.
//!
//! # What this module is not
//!
//! These functions build argv; they do not spawn. The caller decides how to run
//! the result, because that varies -- piped stdio for the transcript printer,
//! `output()` for a diagnostic, a worker thread for the updater.
//!
//! So that this file is a complete audit surface, here is every process the app
//! starts whose spawn lives elsewhere:
//!
//! - `crate::ssh` and `crate::sftp` build the `ssh` and `sftp` argv, including
//!   the askpass wiring. They are separate because they are the two adapters
//!   with real protocol surface, not because they are exempt.
//! - `crate::workstation::ExternalTerminalPlan` spawns a detected terminal
//!   emulator around an argv built here or by the SSH adapter.
//! - `native_window::restart_into_new_build` `exec`s the freshly built binary
//!   at `<root>/target/release/openxterm`. A derived path, no arguments.
//! - `crate::host_stats` spawns the status bar's metric collector, twice over:
//!   `stats_command` wraps the SSH adapter's argv for a remote session, and
//!   `local_stats_command` is `sh -c` on a fixed script for this machine. Both
//!   argvs are fully determined -- the script is a `const &str` and nothing is
//!   interpolated into either -- so neither has an injection surface.
//!
//! Nothing else in `src/` constructs a program invocation. `grep -rn
//! "Command::new" -r src/native_window/` should only ever show spawns of an
//! argv built here or by those adapters -- if it shows a literal program name,
//! something was added in the wrong place.

/// Network diagnostics runnable from the Network Tools workspace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetworkTool {
    Ping,
    DnsLookup,
    TraceRoute,
    Whois,
    PortCheck,
}

impl NetworkTool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ping => "Ping",
            Self::DnsLookup => "DNS lookup",
            Self::TraceRoute => "Traceroute",
            Self::Whois => "Whois",
            Self::PortCheck => "Port check",
        }
    }
}

fn describe_diagnostic_error(error: crate::diagnostics::DiagnosticPlanError) -> String {
    use crate::diagnostics::DiagnosticPlanError;
    match error {
        DiagnosticPlanError::MissingTarget => "network target is required",
        DiagnosticPlanError::InvalidPort => "port must be between 1 and 65535",
        DiagnosticPlanError::UnsafeBound => "ping count must be between 1 and 10",
        DiagnosticPlanError::UnsafeTarget => {
            "network target may only contain letters, digits, '.', '-', '_', and ':'"
        }
        DiagnosticPlanError::UnsafePortRange => "port range scans are not supported",
    }
    .to_string()
}

/// Build the validated argv for a network tool run. `port` is only
/// consulted for [`NetworkTool::PortCheck`].
pub fn network_tool_argv(
    tool: NetworkTool,
    target: &str,
    port: &str,
) -> Result<Vec<String>, String> {
    use crate::diagnostics::{DiagnosticTarget, NetworkDiagnosticPlan};

    let target = DiagnosticTarget::new(target).map_err(describe_diagnostic_error)?;
    let plan = match tool {
        NetworkTool::Ping => NetworkDiagnosticPlan::ping(target, 4),
        NetworkTool::DnsLookup => NetworkDiagnosticPlan::dns_lookup(target),
        NetworkTool::TraceRoute => NetworkDiagnosticPlan::trace_route(target),
        NetworkTool::Whois => NetworkDiagnosticPlan::whois(target),
        NetworkTool::PortCheck => {
            let port = port
                .trim()
                .parse::<u16>()
                .map_err(|_| "port must be between 1 and 65535".to_string())?;
            NetworkDiagnosticPlan::tcp_port_check(target, port)
        }
    }
    .map_err(describe_diagnostic_error)?;
    Ok(plan.argv().to_vec())
}

/// Build the argv for a serial console session, choosing the first entry
/// of `tools` (preference-ordered; injectable for tests — pass
/// [`available_serial_tools`] in production).
pub fn serial_console_argv(
    device: &str,
    baud: &str,
    tools: &[&str],
) -> Result<Vec<String>, String> {
    let device = device.trim();
    if device.is_empty() {
        return Err("serial device path is required".to_string());
    }
    if !device.starts_with("/dev/")
        || device.contains("..")
        || !device
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '_' | '-' | '.'))
    {
        return Err("serial device must be a /dev path without special characters".to_string());
    }
    let baud = baud.trim();
    let baud: u32 = if baud.is_empty() {
        115_200
    } else {
        baud.parse()
            .map_err(|_| "baud rate must be a number".to_string())?
    };
    if !(50..=4_000_000).contains(&baud) {
        return Err("baud rate must be between 50 and 4000000".to_string());
    }

    match tools.first().copied() {
        Some("picocom") => Ok(vec![
            "picocom".to_string(),
            "-b".to_string(),
            baud.to_string(),
            device.to_string(),
        ]),
        Some("minicom") => Ok(vec![
            "minicom".to_string(),
            "-b".to_string(),
            baud.to_string(),
            "-D".to_string(),
            device.to_string(),
        ]),
        Some("screen") => Ok(vec![
            "screen".to_string(),
            device.to_string(),
            baud.to_string(),
        ]),
        _ => Err("no serial console helper found: install picocom, minicom, or screen".to_string()),
    }
}

/// Serial console helpers present on `$PATH`, in preference order.
pub fn available_serial_tools() -> Vec<&'static str> {
    tools_on_path(&["picocom", "minicom", "screen"])
}

/// VNC viewers present on `$PATH`, in preference order.
pub fn available_vnc_tools() -> Vec<&'static str> {
    // `xtigervncviewer` is TigerVNC's own name on Debian and Ubuntu, where
    // `vncviewer` is only an optional alternatives link.
    tools_on_path(&["vncviewer", "xtigervncviewer", "gvncviewer", "remmina"])
}

/// RDP clients present on `$PATH`, in preference order.
pub fn available_rdp_tools() -> Vec<&'static str> {
    // FreeRDP 3, current on Ubuntu 24.10+, Debian 13 and Fedora 40+, names
    // its clients `xfreerdp3` and `sdl-freerdp3`; only looking for FreeRDP
    // 2's `xfreerdp` reported no client with FreeRDP installed.
    tools_on_path(&["xfreerdp", "xfreerdp3", "sdl-freerdp3", "remmina"])
}

fn tools_on_path(candidates: &[&'static str]) -> Vec<&'static str> {
    candidates
        .iter()
        .copied()
        .filter(|tool| {
            std::env::var_os("PATH").is_some_and(|path| {
                std::env::split_paths(&path).any(|dir| dir.join(tool).is_file())
            })
        })
        .collect()
}

/// Whether a telnet client is present on `$PATH`.
pub fn telnet_available() -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("telnet").is_file()))
}

/// Build the argv for a telnet connection to `host` on `port` (default
/// 23). Telnet is supported only with clear insecure-protocol warnings in
/// the UI: everything - including any password typed - travels the
/// network in plaintext. The host is strictly validated (hostname/IPv4
/// characters only, no leading `-`) so it can never smuggle options or
/// shell syntax into the spawned client.
pub fn telnet_argv(host: &str, port: &str) -> Result<Vec<String>, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("telnet host is required".to_string());
    }
    if host.starts_with('-')
        || !host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-'))
    {
        return Err("telnet host must be a plain hostname or IPv4 address".to_string());
    }
    let port = port.trim();
    let port: u16 = if port.is_empty() {
        23
    } else {
        port.parse()
            .map_err(|_| "telnet port must be a number between 1 and 65535".to_string())?
    };
    if port == 0 {
        return Err("telnet port must be between 1 and 65535".to_string());
    }
    Ok(vec![
        "telnet".to_string(),
        host.to_string(),
        port.to_string(),
    ])
}

/// Validate a bare hostname or IPv4 address for an insecure-protocol
/// launcher: alphanumerics plus `.`/`-` only, non-empty, and no leading
/// `-` so it can never be read as an option by the spawned client.
fn validate_insecure_host(host: &str, label: &str) -> Result<String, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err(format!("{label} host is required"));
    }
    if host.starts_with('-')
        || !host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-'))
    {
        return Err(format!(
            "{label} host must be a plain hostname or IPv4 address"
        ));
    }
    Ok(host.to_string())
}

/// Parse an optional port string, defaulting to `default_port` when blank
/// and rejecting anything outside 1..=65535.
fn parse_insecure_port(port: &str, default_port: u16, label: &str) -> Result<u16, String> {
    let port = port.trim();
    if port.is_empty() {
        return Ok(default_port);
    }
    let port: u16 = port
        .parse()
        .map_err(|_| format!("{label} port must be a number between 1 and 65535"))?;
    if port == 0 {
        return Err(format!("{label} port must be between 1 and 65535"));
    }
    Ok(port)
}

/// Whether an rlogin client is present on `$PATH`.
pub fn rlogin_available() -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("rlogin").is_file()))
}

/// Build the argv for an rlogin connection to `host`, optionally as
/// `username` (`-l`). Like telnet, rlogin is a cleartext legacy protocol
/// offered only behind an explicit insecure-protocol warning; the host
/// and username are strictly validated so neither can smuggle options.
pub fn rlogin_argv(host: &str, username: &str) -> Result<Vec<String>, String> {
    let host = validate_insecure_host(host, "rlogin")?;
    let username = username.trim();
    let mut argv = vec!["rlogin".to_string(), host];
    if !username.is_empty() {
        if username.starts_with('-')
            || username
                .chars()
                .any(|ch| ch.is_control() || matches!(ch, '/' | ':' | '@' | ' '))
        {
            return Err("rlogin username contains unsupported characters".to_string());
        }
        argv.push("-l".to_string());
        argv.push(username.to_string());
    }
    Ok(argv)
}

/// Build the argv for a raw TCP socket connection to `host` on `port`
/// using `nc` (netcat). A raw socket sends bytes with no framing or
/// encryption whatsoever, so it is offered only behind an insecure
/// warning and with the same strict host validation as telnet/rlogin.
pub fn raw_socket_argv(host: &str, port: &str) -> Result<Vec<String>, String> {
    let host = validate_insecure_host(host, "raw socket")?;
    let port = port.trim();
    if port.is_empty() {
        return Err("raw socket port is required".to_string());
    }
    let port = parse_insecure_port(port, 0, "raw socket")?;
    Ok(vec!["nc".to_string(), host, port.to_string()])
}

/// Whether a netcat client (`nc`) is present on `$PATH`.
pub fn raw_socket_available() -> bool {
    program_on_path("nc", std::env::var_os("PATH").as_deref())
}

/// Whether `program` is a file in one of the directories of `path` (a
/// `$PATH`-style list). `path` is passed in so tests can supply their own.
pub fn program_on_path(program: &str, path: Option<&std::ffi::OsStr>) -> bool {
    path.is_some_and(|path| std::env::split_paths(path).any(|dir| dir.join(program).is_file()))
}

/// The Debian/Ubuntu package that provides a network tool's program, for the
/// message shown when it is missing.
pub fn network_tool_package(program: &str) -> Option<&'static str> {
    match program {
        "ping" => Some("iputils-ping"),
        "tracepath" => Some("iputils-tracepath"),
        "whois" => Some("whois"),
        "nc" => Some("netcat-openbsd"),
        "getent" => Some("libc-bin"),
        _ => None,
    }
}

/// What to say when a network tool's program is not on `path`, or `None`
/// when it is there. Checked before spawning: a missing program used to
/// fail the terminal spawn, fall through to the external-terminal fallback,
/// and report that fallback's error instead of the missing program.
pub fn missing_network_tool(argv: &[String], path: Option<&std::ffi::OsStr>) -> Option<String> {
    let program = argv.first()?;
    if program.contains('/') || program_on_path(program, path) {
        return None;
    }
    Some(match network_tool_package(program) {
        Some(package) => format!(
            "`{program}` is not installed. Install the `{package}` package (for example \
             `sudo apt install {package}`) and try again."
        ),
        None => format!("`{program}` is not installed or not on PATH."),
    })
}

/// Validate a `host` or `host:port` remote-desktop target: hostname or
/// IPv4 characters only, no option injection (leading `-`), and a numeric
/// port/display after an optional single colon.
fn validate_remote_desktop_target(target: &str) -> Result<String, String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("remote desktop host is required".to_string());
    }
    let (host, port) = match target.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (target, None),
    };
    if host.is_empty()
        || host.starts_with('-')
        || !host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-'))
    {
        return Err("host must be a plain hostname or IPv4 address".to_string());
    }
    if let Some(port) = port {
        if port.is_empty() || !port.chars().all(|ch| ch.is_ascii_digit()) {
            return Err("port/display after ':' must be numeric".to_string());
        }
    }
    Ok(target.to_string())
}

/// Build the argv for launching an installed VNC viewer against
/// `host[:display-or-port]`. Mature clients are integrated rather than
/// reimplementing the protocol.
pub fn vnc_viewer_argv(target: &str, tools: &[&str]) -> Result<Vec<String>, String> {
    let target = validate_remote_desktop_target(target)?;
    match tools.first().copied() {
        Some(tool @ ("vncviewer" | "xtigervncviewer" | "gvncviewer")) => {
            Ok(vec![tool.to_string(), target])
        }
        Some("remmina") => Ok(vec![
            "remmina".to_string(),
            "-c".to_string(),
            format!("vnc://{target}"),
        ]),
        _ => Err("no VNC viewer found: install tigervnc-viewer, gvncviewer or remmina".to_string()),
    }
}

/// Build the argv for launching an installed RDP client against
/// `host[:port]`, optionally authenticating as `username`.
pub fn rdp_client_argv(
    target: &str,
    username: &str,
    tools: &[&str],
) -> Result<Vec<String>, String> {
    let target = validate_remote_desktop_target(target)?;
    let username = username.trim();
    if username.starts_with('-')
        || username
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '/' | ':' | '@'))
    {
        return Err("RDP username contains unsupported characters".to_string());
    }
    match tools.first().copied() {
        // FreeRDP 2 and 3 take the same arguments.
        Some(tool @ ("xfreerdp" | "xfreerdp3" | "sdl-freerdp3")) => {
            let mut argv = vec![tool.to_string(), format!("/v:{target}")];
            if !username.is_empty() {
                argv.push(format!("/u:{username}"));
            }
            Ok(argv)
        }
        Some("remmina") => {
            let url = if username.is_empty() {
                format!("rdp://{target}")
            } else {
                format!("rdp://{username}@{target}")
            };
            Ok(vec!["remmina".to_string(), "-c".to_string(), url])
        }
        _ => Err(
            "no RDP client found: install FreeRDP (freerdp3-x11 or freerdp2-x11) or remmina"
                .to_string(),
        ),
    }
}
/// The argv that asks GNOME whether animations are on, for reduced motion
/// ([`crate::controllers::motion::desktop_reduces_motion`] reads its answer).
pub fn desktop_animations_argv() -> Vec<String> {
    [
        "gsettings",
        "get",
        "org.gnome.desktop.interface",
        "enable-animations",
    ]
    .map(str::to_string)
    .to_vec()
}

/// Build the argv for a coloured unified diff of `old` against `new`, each
/// shown under its label. Paths are their own argv elements.
pub fn diff_argv(
    old_label: &str,
    old: &std::path::Path,
    new_label: &str,
    new: &std::path::Path,
) -> Vec<String> {
    vec![
        "diff".to_string(),
        "-u".to_string(),
        "--color=always".to_string(),
        "--label".to_string(),
        old_label.to_string(),
        "--label".to_string(),
        new_label.to_string(),
        "--".to_string(),
        old.display().to_string(),
        new.display().to_string(),
    ]
}

/// Build the argv for opening `path` in a terminal editor. `editor` is
/// the `$EDITOR`/`$VISUAL` value (may be blank); it is split on
/// whitespace so `"code --wait"` style commands work, and falls back to
/// the first of nano/vi found on `$PATH`, then plain `vi`. The file path
/// is passed as its own argv element, never interpolated into a string,
/// so spaces or shell metacharacters in it are inert.
pub fn editor_argv(editor: &str, path: &std::path::Path) -> Vec<String> {
    let mut parts: Vec<String> = editor
        .split_whitespace()
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if parts.is_empty() {
        let found = ["nano", "vi"].into_iter().find(|tool| {
            std::env::var_os("PATH").is_some_and(|path| {
                std::env::split_paths(&path).any(|dir| dir.join(tool).is_file())
            })
        });
        parts.push(found.unwrap_or("vi").to_string());
    }
    parts.push(path.to_string_lossy().into_owned());
    parts
}

/// Build the argv that hands a local file or folder to the desktop's default
/// application for it: the file manager for a folder, a text viewer for a log.
/// The path is its own argv element, so nothing in it is interpreted.
pub fn open_with_desktop_argv(path: &std::path::Path) -> Vec<String> {
    let opener = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    vec![opener.to_string(), path.to_string_lossy().into_owned()]
}

/// Split a saved local session's command line into argv, honoring single and
/// double quotes so a program path containing spaces can be saved.
///
/// Deliberately not a shell: no globbing, no variable expansion, no pipelines.
/// The string is turned into an argv and executed directly, so a value like
/// `sh -c 'echo $HOME'` runs `sh` with two arguments rather than letting this
/// function interpret `$HOME` or `;` itself.
pub fn split_command_line(line: &str) -> Result<Vec<String>, String> {
    let mut argv = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;

    for character in line.chars() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => current.push(character),
            None if character == '\'' || character == '"' => {
                // An empty quoted string is still an argument.
                started = true;
                quote = Some(character);
            }
            None if character.is_whitespace() => {
                if started {
                    argv.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            None => {
                started = true;
                current.push(character);
            }
        }
    }
    if quote.is_some() {
        return Err("unbalanced quote in command line".to_string());
    }
    if started {
        argv.push(current);
    }
    if argv.is_empty() {
        return Err("command line is empty".to_string());
    }
    Ok(argv)
}
/// Printing commands OpenXterm will hand a transcript to, in preference order.
/// Empty means no printing tool is installed, which the menu says plainly
/// rather than failing silently.
pub fn available_print_tools() -> Vec<&'static str> {
    tools_on_path(&["lpr", "lp"])
}

/// Build the argv that prints a terminal transcript, choosing the first entry
/// of `tools` (preference-ordered; injectable for tests -- pass
/// [`available_print_tools`] in production).
///
/// The transcript is written to the child's stdin by the caller, so no part of
/// the text is ever an argument and nothing reaches the filesystem.
pub fn print_transcript_argv(tools: &[&str]) -> Result<Vec<String>, String> {
    match tools.first().copied() {
        Some(tool) => Ok(vec![tool.to_string()]),
        None => Err("no printing command found: install lpr or lp (CUPS)".to_string()),
    }
}
/// The argv that lists the X11 authority cookies for the current display.
///
/// Fixed: nothing user-controlled reaches it. The caller only runs it when
/// `DISPLAY` is actually set, and treats a failure as a diagnostic finding
/// rather than an error.
pub fn xauth_list_argv() -> Vec<String> {
    vec!["xauth".to_string(), "list".to_string()]
}

/// The argv the in-place updater uses to fast-forward a source checkout.
///
/// `--ff-only` is the safety property: a diverged checkout fails rather than
/// producing a merge the user did not ask for. The working directory is set by
/// the caller, not passed as an argument.
pub fn git_fast_forward_argv() -> Vec<String> {
    vec![
        "git".to_string(),
        "pull".to_string(),
        "--ff-only".to_string(),
    ]
}

/// The argv the in-place updater uses to rebuild the release binary.
///
/// `--locked` is the safety property: the build uses the committed
/// `Cargo.lock` and fails if it would have to change it, so an update cannot
/// silently pull a different dependency graph than the one that was reviewed.
pub fn cargo_release_build_argv() -> Vec<String> {
    vec![
        "cargo".to_string(),
        "build".to_string(),
        "--release".to_string(),
        "--locked".to_string(),
    ]
}

/// The argv for a local shell tab: `$SHELL`, or what every system has.
///
/// Windows has no such variable, so one that is set there comes from Git Bash
/// or the like, with a path only that understands.
pub fn local_shell_argv() -> Vec<String> {
    if cfg!(windows) {
        return vec!["powershell.exe".to_string()];
    }
    vec![std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())]
}

/// The installer run that checks for (`check`) or installs a newer release
/// over a release installation under `prefix`. The installer is the copy that
/// came out of the verified tarball ([`crate::controllers::release_install`]),
/// run by bash with every value its own argument: no shell string is built.
pub fn release_installer_argv(
    installer: &std::path::Path,
    prefix: &std::path::Path,
    check: bool,
) -> Vec<String> {
    let mut argv = vec![
        "bash".to_string(),
        installer.to_string_lossy().into_owned(),
        "--prefix".to_string(),
        prefix.to_string_lossy().into_owned(),
    ];
    if check {
        argv.push("--check".to_string());
    }
    argv
}
