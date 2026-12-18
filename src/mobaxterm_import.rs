//! Reader for MobaXterm's saved sessions: a `.mxtsessions` export, or the
//! bookmark sections of a full `MobaXterm.ini`.
//!
//! The format is an INI file. Each folder is a `[Bookmarks]` or
//! `[Bookmarks_N]` section whose `SubRep` key names the folder path with
//! backslashes (empty for the root). Every other key in the section is a
//! session: its name, then a value of `#`-separated sections, each a list of
//! `%`-separated fields:
//!
//! ```text
//! name=<1>#<icon>#<type>%<host>%<port>%<user>%...#<terminal>#<tab mode>#<comment>#<tab color>
//! ```
//!
//! Section 1 is empty in exports and a single space when MobaXterm's session
//! editor writes it. Section 2 is the bookmark *icon*, which the user can
//! change; the session type is the first connection field, numbered in the
//! order of MobaXterm's session-type picker. Fields are 1-based in the notes
//! below, so field `n` is `fields[n - 1]`. Booleans are `-1` for on and `0`
//! for off, and a literal `%` or `#` inside a field is written `__POURCENT__`
//! or `__DIEZE__`.
//!
//! What is carried over is what maps cleanly onto a saved session here. Two
//! things deliberately are not:
//!
//! - **X11 forwarding.** MobaXterm enables it on every new session because it
//!   bundles an X server. Turning it on for every imported host would widen
//!   what each of them can reach on this display; it stays a per-session
//!   choice.
//! - **Secrets.** The format holds none; passwords live in MobaXterm's own
//!   store, which this does not read.
//!
//! A username written `[name]` is not a username: it points at the saved
//! credential *name*. A full `MobaXterm.ini` keeps those in `[Credentials]`
//! as `name=username:<encrypted password>`; only the username, before the
//! first `:`, is read. A `.mxtsessions` export has no credentials, so such a
//! session gets the local username and is listed in
//! [`MobaXtermImport::unresolved_credentials`] for the user to check.
//!
//! The terminal section (4) carries over where it was changed from
//! MobaXterm's default: font size and foreground/background colours become
//! a [`TerminalLook`], which the caller turns into a terminal profile of the
//! same name, and the session is pointed at it. A session left at the
//! default keeps OpenXterm's own appearance rather than MobaXterm's grey.
//! Font *families* are not carried over: MobaXterm's are Windows fonts.
//!
//! Sessions with no Linux counterpart here (WSL, Windows shells, FTP,
//! XDMCP, Mosh, the embedded browser, S3) are reported as skipped with the
//! reason, never dropped silently.

use crate::sessions::{AuthMethod, SessionKind, SessionProfile};

/// A session that could not be imported, and why.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkippedSession {
    pub name: String,
    pub reason: String,
}

/// A terminal appearance a MobaXterm session asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalLook {
    /// The terminal profile (and colour theme) name the session points at.
    pub name: String,
    /// OpenXterm font size, scaled from MobaXterm's points; `None` when the
    /// session kept MobaXterm's default size.
    pub font_size: Option<f32>,
    pub foreground: [u8; 3],
    pub background: [u8; 3],
}

/// Everything read from one file.
#[derive(Clone, Debug, Default)]
pub struct MobaXtermImport {
    pub profiles: Vec<SessionProfile>,
    /// Each distinct terminal look the imported sessions point at.
    pub looks: Vec<TerminalLook>,
    pub skipped: Vec<SkippedSession>,
    /// Sessions whose username named a MobaXterm saved credential this file
    /// does not contain, as `(session, credential)`. They were given the
    /// default username instead.
    pub unresolved_credentials: Vec<(String, String)>,
}

/// MobaXterm's session types, by their index in its session-type picker.
const TYPE_NAMES: [&str; 15] = [
    "SSH", "Telnet", "Rsh", "XDMCP", "RDP", "VNC", "FTP", "SFTP", "Serial", "File", "Shell",
    "Browser", "Mosh", "AWS S3", "WSL",
];

/// The default icon of each type, for old lines whose type field is missing.
const DEFAULT_ICONS: [(u32, usize); 15] = [
    (109, 0),
    (98, 1),
    (100, 2),
    (88, 3),
    (91, 4),
    (128, 5),
    (130, 6),
    (140, 7),
    (131, 8),
    (84, 9),
    (97, 10),
    (313, 11),
    (145, 12),
    (343, 13),
    (151, 14),
];

/// Parse `contents` (a `.mxtsessions` file or `MobaXterm.ini`). `default_user`
/// fills SSH sessions saved without a username, which MobaXterm would have
/// prompted for at login.
pub fn parse_mobaxterm_sessions(contents: &str, default_user: &str) -> MobaXtermImport {
    let mut import = MobaXtermImport::default();
    let credentials = credential_users(contents);
    let mut in_bookmarks = false;
    let mut folder: Option<String> = None;

    for raw in contents.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let section = &trimmed[1..trimmed.len() - 1];
            in_bookmarks = section == "Bookmarks"
                || section
                    .strip_prefix("Bookmarks_")
                    .is_some_and(|suffix| suffix.chars().all(|c| c.is_ascii_digit()));
            folder = None;
            continue;
        }
        if !in_bookmarks {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "SubRep" => {
                let path = value
                    .split(['\\', '/'])
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("/");
                folder = (!path.is_empty()).then_some(path);
            }
            "ImgNum" => {}
            name => match parse_session(name.trim(), value, folder.as_deref(), default_user) {
                Ok(mut profile) => {
                    resolve_credential(&mut profile, &credentials, default_user, &mut import);
                    if let Some(jump) = profile.jump_host.as_deref_mut() {
                        let mut ignored = MobaXtermImport::default();
                        resolve_credential(jump, &credentials, default_user, &mut ignored);
                        import.unresolved_credentials.extend(
                            ignored
                                .unresolved_credentials
                                .into_iter()
                                .map(|(_, credential)| (profile.name.clone(), credential)),
                        );
                    }
                    if let Some(look) = terminal_look(value) {
                        profile.terminal_profile = Some(look.name.clone());
                        if !import.looks.contains(&look) {
                            import.looks.push(look);
                        }
                    }
                    import.profiles.push(profile);
                }
                Err(reason) => import.skipped.push(SkippedSession {
                    name: name.trim().to_string(),
                    reason,
                }),
            },
        }
    }
    import
}

/// MobaXterm's defaults for a new session's terminal: 10 pt, light grey on
/// near-black.
const DEFAULT_FONT_POINTS: u32 = 10;
const DEFAULT_FOREGROUND: [u8; 3] = [236, 236, 236];
const DEFAULT_BACKGROUND: [u8; 3] = [30, 30, 30];
/// OpenXterm's default font size, which MobaXterm's 10 pt maps onto.
const OPENXTERM_DEFAULT_FONT_SIZE: f32 = 14.0;

/// The look in a session line's terminal section (fields 2 size, 7
/// foreground, 8 background), or `None` when it is MobaXterm's default or
/// unreadable.
fn terminal_look(value: &str) -> Option<TerminalLook> {
    let section = value.split('#').nth(3)?;
    let fields: Vec<&str> = section.split('%').collect();
    let field = |n: usize| fields.get(n - 1).copied().unwrap_or("");
    let points = field(2)
        .parse::<u32>()
        .ok()
        .filter(|points| (4..=72).contains(points));
    let foreground = rgb(field(7));
    let background = rgb(field(8));
    let size_changed = points.is_some_and(|points| points != DEFAULT_FONT_POINTS);
    let colors_changed = matches!((foreground, background), (Some(fg), Some(bg))
        if fg != DEFAULT_FOREGROUND || bg != DEFAULT_BACKGROUND);
    if !size_changed && !colors_changed {
        return None;
    }
    let foreground = foreground.unwrap_or(DEFAULT_FOREGROUND);
    let background = background.unwrap_or(DEFAULT_BACKGROUND);
    let font_size = points.filter(|_| size_changed).map(|points| {
        (points as f32 * OPENXTERM_DEFAULT_FONT_SIZE / DEFAULT_FONT_POINTS as f32).round()
    });
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    let mut name = format!("MobaXterm {} on {}", hex(foreground), hex(background));
    if let Some(points) = points.filter(|_| size_changed) {
        name.push_str(&format!(", {points} pt"));
    }
    Some(TerminalLook {
        name,
        font_size,
        foreground,
        background,
    })
}

/// `"r,g,b"` as written in a MobaXterm terminal section.
fn rgb(field: &str) -> Option<[u8; 3]> {
    let parts: Vec<u8> = field
        .split(',')
        .map(|part| part.trim().parse::<u8>())
        .collect::<Result<_, _>>()
        .ok()?;
    <[u8; 3]>::try_from(parts).ok()
}

/// `name -> username` for every saved credential in a `[Credentials]`
/// section. The encrypted password after the `:` is never read.
fn credential_users(contents: &str) -> std::collections::HashMap<String, String> {
    let mut users = std::collections::HashMap::new();
    let mut in_credentials = false;
    for raw in contents.lines() {
        let line = raw.trim_end_matches('\r').trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_credentials = line == "[Credentials]";
            continue;
        }
        if !in_credentials {
            continue;
        }
        if let Some((name, value)) = line.split_once('=') {
            let user = value.split(':').next().unwrap_or("").trim();
            if !user.is_empty() {
                users.insert(name.trim().to_string(), user.to_string());
            }
        }
    }
    users
}

/// Replace a `[name]` credential reference in `profile.username` with that
/// credential's username, or the default one when the file does not have it.
fn resolve_credential(
    profile: &mut SessionProfile,
    credentials: &std::collections::HashMap<String, String>,
    default_user: &str,
    import: &mut MobaXtermImport,
) {
    let Some(credential) = profile
        .username
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .map(str::to_string)
    else {
        return;
    };
    match credentials.get(&credential) {
        Some(user) => profile.username = user.clone(),
        None => {
            profile.username = default_user.to_string();
            import
                .unresolved_credentials
                .push((profile.name.clone(), credential));
        }
    }
}

fn parse_session(
    name: &str,
    value: &str,
    folder: Option<&str>,
    default_user: &str,
) -> Result<SessionProfile, String> {
    let sections: Vec<&str> = value.split('#').collect();
    let icon = sections
        .get(1)
        .and_then(|icon| icon.trim().parse::<u32>().ok());
    let (Some(icon), Some(connection)) = (icon, sections.get(2)) else {
        return Err("not a MobaXterm session line".into());
    };
    if !sections[0].trim().is_empty() {
        return Err("not a MobaXterm session line".into());
    }
    let fields: Vec<String> = connection.split('%').map(unescape).collect();
    let field = |n: usize| fields.get(n - 1).map(String::as_str).unwrap_or("");

    let type_index = match field(1).parse::<usize>() {
        Ok(index) => index,
        Err(_) => DEFAULT_ICONS
            .iter()
            .find(|(default_icon, _)| *default_icon == icon)
            .map(|(_, index)| *index)
            .ok_or_else(|| format!("unknown MobaXterm session icon {icon}"))?,
    };
    let type_name = TYPE_NAMES.get(type_index).copied().unwrap_or("unknown");

    let mut profile = SessionProfile {
        name: name.to_string(),
        folder: folder.map(str::to_string),
        ..SessionProfile::default()
    };
    match type_index {
        // SSH: 2 host, 3 port, 4 user, 7 compression, 8 command to run,
        // 9-11 gateway host/port/login, 12 keep the shell after it,
        // 15 private key, 16 gateway key.
        0 => {
            profile.kind = SessionKind::Ssh;
            set_endpoint(&mut profile, field(2), field(3), 22)?;
            profile.username = non_empty(field(4)).unwrap_or(default_user).to_string();
            profile.compression = field(7) == "-1";
            profile.command = non_empty(field(8)).map(str::to_string);
            profile.keep_shell_after_command = profile.command.is_some() && field(12) == "-1";
            set_identity(&mut profile, field(15));
            if let Some(gateway) = non_empty(field(9)) {
                let mut jump = SessionProfile::ssh(gateway, gateway, default_user);
                jump.port = field(10).parse().unwrap_or(22);
                if let Some(login) = non_empty(field(11)) {
                    jump.username = login.to_string();
                }
                set_identity(&mut jump, field(16));
                profile.jump_host = Some(Box::new(jump));
            }
        }
        // Telnet: 2 host, 3 port, 4 user.
        1 => {
            profile.kind = SessionKind::Telnet;
            set_endpoint(&mut profile, field(2), field(3), 23)?;
            profile.username = field(4).to_string();
        }
        // Rsh: 2 host, 3 user.
        2 => {
            profile.kind = SessionKind::Rsh;
            set_endpoint(&mut profile, field(2), "", 513)?;
            profile.username = non_empty(field(3)).unwrap_or(default_user).to_string();
        }
        // RDP: 2 host, 3 port, 4 user.
        4 => {
            profile.kind = SessionKind::Rdp;
            set_endpoint(&mut profile, field(2), field(3), 3389)?;
            profile.username = field(4).to_string();
        }
        // VNC: 2 host, 3 port.
        5 => {
            profile.kind = SessionKind::Vnc;
            set_endpoint(&mut profile, field(2), field(3), 5900)?;
        }
        // SFTP: 2 host, 3 port, 4 user, 10 private key.
        7 => {
            profile.kind = SessionKind::Sftp;
            set_endpoint(&mut profile, field(2), field(3), 22)?;
            profile.username = non_empty(field(4)).unwrap_or(default_user).to_string();
            set_identity(&mut profile, field(10));
        }
        // Serial: 3 speed, 9 port. Data bits, stop bits, parity and flow
        // control (fields 4-7) have no setting here; the console tool's
        // defaults apply.
        8 => {
            profile.kind = SessionKind::Serial;
            let device =
                non_empty(field(9)).ok_or_else(|| "serial session has no port".to_string())?;
            profile.device = Some(device.to_string());
            profile.baud = field(3).parse().ok().filter(|baud| *baud > 0);
        }
        _ => return Err(format!("{type_name} sessions have no OpenXterm equivalent")),
    }
    Ok(profile)
}

fn set_endpoint(
    profile: &mut SessionProfile,
    host: &str,
    port: &str,
    default_port: u16,
) -> Result<(), String> {
    profile.host = non_empty(host)
        .ok_or_else(|| "session has no remote host".to_string())?
        .to_string();
    profile.port = port
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .unwrap_or(default_port);
    Ok(())
}

fn set_identity(profile: &mut SessionProfile, key: &str) {
    if let Some(key) = non_empty(key) {
        profile.identity_file = Some(key.to_string());
        profile.auth_method = AuthMethod::IdentityFile;
    }
}

fn non_empty(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

fn unescape(field: &str) -> String {
    field.replace("__POURCENT__", "%").replace("__DIEZE__", "#")
}
