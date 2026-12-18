#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopSession {
    X11,
    Wayland,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct X11Diagnostic {
    messages: Vec<&'static str>,
}

impl X11Diagnostic {
    pub fn inspect(
        display: Option<&str>,
        xauthority: Option<&str>,
        desktop_session: DesktopSession,
    ) -> Self {
        let mut messages = Vec::new();

        if display.unwrap_or_default().trim().is_empty() {
            messages.push("DISPLAY is not set; X11 forwarding cannot launch remote GUI apps.");
        }
        if xauthority.unwrap_or_default().trim().is_empty() {
            messages.push(
                "XAUTHORITY is not set; xauth cookies may be unavailable for forwarded apps.",
            );
        }
        if desktop_session == DesktopSession::Wayland {
            messages.push(
                "Wayland sessions may require XWayland, waypipe, xpra, VNC, or RDP helpers for reliable remote GUI workflows.",
            );
        }

        Self { messages }
    }

    pub fn requires_attention(&self) -> bool {
        !self.messages.is_empty()
    }

    pub fn messages(&self) -> &[&'static str] {
        &self.messages
    }
}

/// What kind of X display `DISPLAY` points at, inferred from its form
/// `[host]:display[.screen]`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayKind {
    /// `DISPLAY` is unset or blank.
    Unset,
    /// A local display such as `:0` (no host component).
    Local,
    /// A loopback display with an offset >= 10, i.e. what `ssh -X`/`-Y`
    /// allocates for a forwarded connection (`localhost:10.0`).
    SshForwarded,
    /// A non-loopback `host:display`, i.e. a direct remote X connection
    /// over TCP — insecure and usually a misconfiguration.
    DirectRemote,
    /// A value that does not parse as an X display specification.
    Malformed,
}

/// The default `ssh` X11 display offset (`X11DisplayOffset`); forwarded
/// displays start here, so a loopback display >= 10 signals forwarding.
const SSH_DISPLAY_OFFSET: u32 = 10;

/// Classify a `DISPLAY` value into a [`DisplayKind`].
pub fn classify_display(display: Option<&str>) -> DisplayKind {
    let display = display.unwrap_or("").trim();
    if display.is_empty() {
        return DisplayKind::Unset;
    }
    // Split off the display number at the last ':'. Everything before is
    // the (optional) host; after is `number[.screen]`.
    let Some((host, tail)) = display.rsplit_once(':') else {
        return DisplayKind::Malformed;
    };
    let number = tail.split('.').next().unwrap_or("");
    let Ok(number) = number.parse::<u32>() else {
        return DisplayKind::Malformed;
    };
    if host.is_empty() {
        return DisplayKind::Local;
    }
    let loopback = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if loopback {
        if number >= SSH_DISPLAY_OFFSET {
            DisplayKind::SshForwarded
        } else {
            // localhost:0-style: a local TCP display, treat as local.
            DisplayKind::Local
        }
    } else {
        DisplayKind::DirectRemote
    }
}

/// The X display number in `DISPLAY` (the `N` in `[host]:N[.screen]`),
/// used to match `xauth` cookie entries.
pub fn display_number(display: &str) -> Option<u32> {
    let (_, tail) = display.trim().rsplit_once(':')?;
    tail.split('.').next()?.parse().ok()
}

/// Whether `xauth list` output contains a cookie for the display number
/// `number`. `xauth` lists entries as `host/unix:N  PROTO  <hex>` (and
/// `#ffff…/unix:N` for hashed hosts), so the reliable signal is the
/// `:N` suffix on the entry's display field.
pub fn xauth_has_cookie_for(xauth_list_output: &str, number: u32) -> bool {
    let suffix = format!(":{number}");
    xauth_list_output.lines().any(|line| {
        line.split_whitespace()
            .next()
            .and_then(|field| field.rsplit_once(':').map(|(_, n)| n))
            .map(|n| n.split('.').next().unwrap_or(n))
            .is_some_and(|n| format!(":{n}") == suffix)
    })
}

/// A single finding in the display diagnostics report, with a severity
/// so the UI can color it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisplayFinding {
    pub level: FindingLevel,
    pub message: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindingLevel {
    Ok,
    Info,
    Warn,
}

impl DisplayFinding {
    fn ok(message: impl Into<String>) -> Self {
        Self {
            level: FindingLevel::Ok,
            message: message.into(),
        }
    }
    fn info(message: impl Into<String>) -> Self {
        Self {
            level: FindingLevel::Info,
            message: message.into(),
        }
    }
    fn warn(message: impl Into<String>) -> Self {
        Self {
            level: FindingLevel::Warn,
            message: message.into(),
        }
    }
}

/// Structured, Linux-native diagnostics for the current display / X11
/// forwarding environment. Pure over its inputs so it is fully testable;
/// the caller supplies environment values and the output of `xauth list`
/// (or `None` when `xauth` is unavailable).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisplayDiagnostics {
    pub session: DesktopSession,
    pub display: Option<String>,
    pub display_kind: DisplayKind,
    pub xauthority: Option<String>,
    pub findings: Vec<DisplayFinding>,
}

impl DisplayDiagnostics {
    pub fn analyze(
        display: Option<&str>,
        xauthority: Option<&str>,
        session: DesktopSession,
        xauth_list_output: Option<&str>,
    ) -> Self {
        let display_kind = classify_display(display);
        let display = display
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let xauthority = xauthority
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let mut findings = Vec::new();

        match display_kind {
            DisplayKind::Unset => findings.push(DisplayFinding::warn(
                "DISPLAY is not set; no X11 GUI app can be launched or forwarded.",
            )),
            DisplayKind::Local => findings.push(DisplayFinding::ok(
                "DISPLAY points at a local X server.",
            )),
            DisplayKind::SshForwarded => findings.push(DisplayFinding::ok(
                "DISPLAY looks like an SSH-forwarded display (loopback, offset >= 10).",
            )),
            DisplayKind::DirectRemote => findings.push(DisplayFinding::warn(
                "DISPLAY points at a direct remote X server over TCP; this is insecure - prefer 'ssh -X'/'-Y' forwarding.",
            )),
            DisplayKind::Malformed => findings.push(DisplayFinding::warn(
                "DISPLAY is set but not a valid X display specification.",
            )),
        }

        if session == DesktopSession::Wayland {
            findings.push(DisplayFinding::info(
                "This is a Wayland session; forwarded X11 apps run through XWayland. Consider waypipe/xpra/VNC/RDP for Wayland-native remote GUI.",
            ));
        }

        // Cookie checks only make sense for a usable X display.
        let usable = matches!(
            display_kind,
            DisplayKind::Local | DisplayKind::SshForwarded | DisplayKind::DirectRemote
        );
        if usable {
            match (&xauthority, xauth_list_output) {
                (None, _) => findings.push(DisplayFinding::info(
                    "XAUTHORITY is not set; xauth falls back to ~/.Xauthority (usually fine).",
                )),
                (Some(_), None) => findings.push(DisplayFinding::info(
                    "Could not run 'xauth list'; install xauth to verify forwarding cookies.",
                )),
                (Some(_), Some(output)) => {
                    let number = display.as_deref().and_then(display_number);
                    match number {
                        Some(number) if xauth_has_cookie_for(output, number) => {
                            findings.push(DisplayFinding::ok(format!(
                                "An xauth cookie is present for display :{number}."
                            )));
                        }
                        Some(number) => findings.push(DisplayFinding::warn(format!(
                            "No xauth cookie found for display :{number}; forwarded GUI apps will be refused (check 'ssh -X' and that the session is still open)."
                        ))),
                        None => {}
                    }
                }
            }
        }

        Self {
            session,
            display,
            display_kind,
            xauthority,
            findings,
        }
    }

    /// True if any finding is a warning the user should act on.
    pub fn has_warnings(&self) -> bool {
        self.findings
            .iter()
            .any(|finding| finding.level == FindingLevel::Warn)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteGuiWorkflow {
    summary: &'static str,
    helper_tools: [&'static str; 5],
    ui_notes: &'static str,
}

impl RemoteGuiWorkflow {
    pub fn wayland_guidance() -> Self {
        Self {
            summary: "Wayland remote GUI workflows need explicit helper choices.",
            helper_tools: ["XWayland", "waypipe", "xpra", "VNC", "RDP"],
            ui_notes: "OpenXterm is Linux-native and does not embed a Windows-style X server; guide users toward host desktop helpers instead.",
        }
    }

    pub fn summary(&self) -> &str {
        self.summary
    }

    pub fn helper_tools(&self) -> &[&'static str] {
        &self.helper_tools
    }

    pub fn ui_notes(&self) -> &str {
        self.ui_notes
    }
}
