//! Writer for MobaXterm's session format, the inverse of
//! [`crate::mobaxterm_import`]: a `.mxtsessions` file MobaXterm's
//! "Import sessions from file" reads, so sessions can move back as well as in.
//!
//! Each session line copies the shape of a real MobaXterm export — an empty
//! section 1, the type's default icon, the connection fields at the positions
//! the importer reads them from, MobaXterm's default terminal section, and
//! `#0# #-1` for tab mode, comment and tab colour. Fields this has no setting
//! for keep the values MobaXterm itself writes for a new session, with one
//! exception: X11 forwarding is written as the session has it, not as
//! MobaXterm's default of on.
//!
//! What has no MobaXterm field is left behind and the session still
//! exported: port forwards (MobaXterm keeps tunnels in a separate list), agent
//! forwarding, keepalive, tags, colour. Sessions of a kind MobaXterm cannot
//! hold — a local shell, which on Windows means something else, and a raw
//! socket — are reported as skipped, never dropped silently. Secrets are
//! never written; the format has no place for them.

use crate::sessions::{AuthMethod, SessionKind, SessionProfile};

/// What one export produced.
#[derive(Clone, Debug, Default)]
pub struct MobaXtermExport {
    /// The file contents, with the Windows line endings MobaXterm writes.
    pub text: String,
    pub exported: usize,
    pub skipped: Vec<crate::mobaxterm_import::SkippedSession>,
}

/// MobaXterm's terminal section for a new session: its default font, size,
/// colours, `xterm`, and an 80x24 start size.
const DEFAULT_TERMINAL: &str = "MobaFont%10%0%0%-1%15%236,236,236%30,30,30%180,180,192%0%-1%0%%xterm%-1%0%_Std_Colors_0_%80%24%0%1%-1%<none>%%0%0%-1";

/// The 26 SSH connection fields of a new MobaXterm session; 1-based field
/// `n` is index `n - 1`.
const SSH_FIELDS: [&str; 26] = [
    "0", "", "22", "", "", "-1", "0", "", "", "", "", "0", "0", "0", "", "", "-1", "0", "0", "0",
    "", "1080", "", "0", "0", "1",
];

/// Write `profiles` as a `.mxtsessions` file, one bookmark section per
/// folder in the order the folders first appear.
pub fn export_mobaxterm_sessions(profiles: &[SessionProfile]) -> MobaXtermExport {
    let mut export = MobaXtermExport::default();
    // (folder path, session lines), root first.
    let mut folders: Vec<(String, Vec<String>)> = vec![(String::new(), Vec::new())];
    for profile in profiles {
        let line = match session_line(profile) {
            Ok(line) => line,
            Err(reason) => {
                export
                    .skipped
                    .push(crate::mobaxterm_import::SkippedSession {
                        name: profile.name.clone(),
                        reason,
                    });
                continue;
            }
        };
        let folder = profile
            .folder
            .as_deref()
            .unwrap_or("")
            .split('/')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        // MobaXterm builds its tree from the sections, so every parent of a
        // nested folder gets one of its own, even if it holds no session.
        for depth in 1..=folder.len() {
            let path = folder[..depth].join("/");
            if !folders.iter().any(|(existing, _)| *existing == path) {
                folders.push((path, Vec::new()));
            }
        }
        let path = folder.join("/");
        if let Some((_, lines)) = folders.iter_mut().find(|(existing, _)| *existing == path) {
            lines.push(format!("{}={line}", profile.name));
        }
        export.exported += 1;
    }

    let mut text = String::new();
    for (index, (path, lines)) in folders.iter().enumerate() {
        if index == 0 {
            text.push_str("[Bookmarks]\r\n");
        } else {
            text.push_str(&format!("[Bookmarks_{index}]\r\n"));
        }
        text.push_str(&format!("SubRep={}\r\n", path.replace('/', "\\")));
        text.push_str(if index == 0 {
            "ImgNum=42\r\n"
        } else {
            "ImgNum=41\r\n"
        });
        for line in lines {
            text.push_str(line);
            text.push_str("\r\n");
        }
        text.push_str("\r\n");
    }
    export.text = text;
    export
}

fn session_line(profile: &SessionProfile) -> Result<String, String> {
    // The name is the INI key: it ends at the first `=`, and a line break or
    // a leading `[` would start something else.
    if profile.name.contains(['=', '\r', '\n']) || profile.name.trim_start().starts_with('[') {
        return Err("its name cannot be written as a MobaXterm session name".into());
    }
    let (icon, fields) = match profile.kind {
        SessionKind::Ssh => (109, ssh_fields(profile)),
        SessionKind::Telnet => (
            98,
            vec![
                "1".into(),
                escape(&profile.host),
                profile.port.to_string(),
                escape(&profile.username),
            ],
        ),
        SessionKind::Rsh => (
            100,
            vec!["2".into(), escape(&profile.host), escape(&profile.username)],
        ),
        SessionKind::Rdp => (
            91,
            vec![
                "4".into(),
                escape(&profile.host),
                profile.port.to_string(),
                escape(&profile.username),
            ],
        ),
        SessionKind::Vnc => (
            128,
            vec!["5".into(), escape(&profile.host), profile.port.to_string()],
        ),
        SessionKind::Sftp => {
            let mut fields = vec![String::new(); 10];
            fields[0] = "7".into();
            fields[1] = escape(&profile.host);
            fields[2] = profile.port.to_string();
            fields[3] = escape(&profile.username);
            fields[9] = escape(identity_file(profile));
            (140, fields)
        }
        // 3 speed, 4-7 data bits/stop bits/parity/flow as MobaXterm's
        // defaults (8, 1, none, none), 8 its default serial engine, 9 port.
        SessionKind::Serial => {
            let device = profile
                .device
                .as_deref()
                .ok_or_else(|| "it has no serial device".to_string())?;
            (
                131,
                vec![
                    "8".into(),
                    String::new(),
                    profile.baud.unwrap_or(9600).to_string(),
                    "3".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                    "2".into(),
                    escape(device),
                ],
            )
        }
        SessionKind::Local => {
            return Err("a local shell in MobaXterm is a Windows shell".into());
        }
        SessionKind::RawSocket => {
            return Err("MobaXterm has no raw socket sessions".into());
        }
    };
    Ok(format!(
        "#{icon}#{}#{DEFAULT_TERMINAL}#0# #-1",
        fields.join("%")
    ))
}

fn ssh_fields(profile: &SessionProfile) -> Vec<String> {
    let mut fields: Vec<String> = SSH_FIELDS.iter().map(|field| field.to_string()).collect();
    let flag = |on: bool| if on { "-1" } else { "0" }.to_string();
    fields[1] = escape(&profile.host);
    fields[2] = profile.port.to_string();
    fields[3] = escape(&profile.username);
    fields[5] = flag(profile.x11_forwarding.is_some());
    fields[6] = flag(profile.compression);
    if let Some(command) = profile.command.as_deref() {
        fields[7] = escape(command);
        fields[11] = flag(profile.keep_shell_after_command);
    }
    if let Some(jump) = profile.jump_host.as_deref() {
        fields[8] = escape(&jump.host);
        fields[9] = jump.port.to_string();
        fields[10] = escape(&jump.username);
        fields[15] = escape(identity_file(jump));
    }
    fields[14] = escape(identity_file(profile));
    fields
}

fn identity_file(profile: &SessionProfile) -> &str {
    match profile.auth_method {
        AuthMethod::IdentityFile => profile.identity_file.as_deref().unwrap_or(""),
        _ => "",
    }
}

/// MobaXterm's escapes for the two separators, and nothing else.
fn escape(field: &str) -> String {
    field.replace('%', "__POURCENT__").replace('#', "__DIEZE__")
}
