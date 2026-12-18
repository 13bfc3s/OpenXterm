//! Port forwards as the user writes them, who can reach them, and what their
//! live status line says.
//!
//! - **The text form** is one forward per line in the session editor:
//!   `local [BIND:]PORT HOST PORT`, `remote [BIND:]PORT HOST PORT` or
//!   `dynamic [BIND:]PORT`. The bind address is optional and means
//!   `127.0.0.1` when left out, which is also the only value written back
//!   without it. Before it could be written at all, editing a session
//!   silently rewrote an imported `0.0.0.0` forward to `127.0.0.1`.
//! - **Reach** is who can use a forward's listening end. Anything but a
//!   loopback bind lets other machines use the tunnel, so it is shown and
//!   confirmed rather than inferred from a spec string.
//! - **Status** of a forward in a standalone tunnel: `ssh` runs with
//!   `ExitOnForwardFailure`, so a tunnel still up after [`SETTLE`] had every
//!   forward accepted. Before that, a listener on the port may be someone
//!   else's, and reporting it as the tunnel's would be a lie.

use std::net::IpAddr;
use std::time::Duration;

use crate::tunnels::{PortForward, PortForwardKind};

/// The bind address a forward gets when the line names none.
pub const DEFAULT_BIND: &str = "127.0.0.1";

/// How long a standalone tunnel's `ssh` must stay up before its forwards
/// count as established. `ExitOnForwardFailure` makes a refused forward end
/// `ssh` well inside this.
pub const SETTLE: Duration = Duration::from_secs(3);

/// Parse the session editor's forward lines. Blank lines are skipped; `l`,
/// `r` and `d` abbreviate the kinds.
pub fn parse_forward_lines(text: &str) -> Result<Vec<PortForward>, String> {
    let mut forwards = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let port = |value: &str| -> Result<u16, String> {
            value
                .parse::<u16>()
                .ok()
                .filter(|port| *port != 0)
                .ok_or_else(|| format!("invalid port '{value}' in forward '{line}'"))
        };
        let listen = |value: &str| -> Result<(String, u16), String> {
            let (bind, bind_port) = split_bind(value).ok_or_else(|| {
                format!("invalid listening address '{value}' in forward '{line}'")
            })?;
            Ok((bind, port(bind_port)?))
        };
        let forward = match (parts[0].to_ascii_lowercase().as_str(), parts.len()) {
            ("local" | "l", 4) => {
                let (bind, bind_port) = listen(parts[1])?;
                PortForward::new(
                    PortForwardKind::Local,
                    bind,
                    bind_port,
                    parts[2],
                    port(parts[3])?,
                )
            }
            ("remote" | "r", 4) => {
                let (bind, bind_port) = listen(parts[1])?;
                PortForward::new(
                    PortForwardKind::Remote,
                    bind,
                    bind_port,
                    parts[2],
                    port(parts[3])?,
                )
            }
            ("dynamic" | "d", 2) => {
                let (bind, bind_port) = listen(parts[1])?;
                PortForward::dynamic_on(bind, bind_port)
            }
            _ => {
                return Err(format!(
                    "invalid forward '{line}': expected 'local|remote [ADDRESS:]PORT HOST PORT' \
                     or 'dynamic [ADDRESS:]PORT'"
                ))
            }
        };
        forwards.push(forward);
    }
    Ok(forwards)
}

/// The session editor's text for `forwards`; [`parse_forward_lines`] reads
/// it back to the same forwards.
pub fn format_forward_lines(forwards: &[PortForward]) -> String {
    forwards
        .iter()
        .map(|forward| {
            let listen = format_bind(forward.bind_host(), forward.bind_port());
            match forward.kind() {
                PortForwardKind::Local | PortForwardKind::Remote => format!(
                    "{} {listen} {} {}",
                    if forward.kind() == PortForwardKind::Local {
                        "local"
                    } else {
                        "remote"
                    },
                    forward.destination_host().unwrap_or_default(),
                    forward.destination_port().unwrap_or_default()
                ),
                PortForwardKind::Dynamic => format!("dynamic {listen}"),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `PORT`, `ADDRESS:PORT` or `[IPV6]:PORT`, split into address and port text.
fn split_bind(value: &str) -> Option<(String, &str)> {
    if let Some(rest) = value.strip_prefix('[') {
        let (address, port) = rest.split_once("]:")?;
        return (!address.is_empty()).then(|| (address.to_string(), port));
    }
    match value.rsplit_once(':') {
        // A bare IPv6 address is ambiguous with its port; it needs brackets.
        Some((address, _)) if address.contains(':') => None,
        Some((address, port)) if !address.is_empty() => Some((address.to_string(), port)),
        Some(_) => None,
        None => Some((DEFAULT_BIND.to_string(), value)),
    }
}

fn format_bind(bind: &str, port: u16) -> String {
    if bind == DEFAULT_BIND {
        port.to_string()
    } else if bind.contains(':') {
        format!("[{bind}]:{port}")
    } else {
        format!("{bind}:{port}")
    }
}

/// Who can use a forward's listening end.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reach {
    /// Only programs on the machine it listens on.
    Loopback,
    /// Other machines, through every interface (`0.0.0.0`, `*`, `::`).
    AllInterfaces,
    /// Other machines, through the one address named.
    Address(String),
}

/// Who can use `forward`'s listening end: on this computer for local and
/// dynamic forwards, on the server for remote ones.
pub fn reach(forward: &PortForward) -> Reach {
    let bind = forward.bind_host().trim();
    let bare = bind.trim_start_matches('[').trim_end_matches(']');
    if matches!(bare, "" | "*" | "0.0.0.0" | "::") {
        return Reach::AllInterfaces;
    }
    if bare.eq_ignore_ascii_case("localhost") {
        return Reach::Loopback;
    }
    match bare.parse::<IpAddr>() {
        Ok(address) if address.is_loopback() => Reach::Loopback,
        _ => Reach::Address(bare.to_string()),
    }
}

/// The warning to show for a forward other machines can use, or `None` for
/// a loopback one. `session` names the server the tunnel goes through.
pub fn exposure_warning(forward: &PortForward, session: &str) -> Option<String> {
    let place = match reach(forward) {
        Reach::Loopback => return None,
        Reach::AllInterfaces => "every network address".to_string(),
        Reach::Address(address) => address,
    };
    let port = forward.bind_port();
    let destination = format!(
        "{}:{}",
        forward.destination_host().unwrap_or_default(),
        forward.destination_port().unwrap_or_default()
    );
    Some(match forward.kind() {
        PortForwardKind::Local => format!(
            "Port {port} listens on {place} of this computer: anyone who can reach it there \
             can connect to {destination} through {session}."
        ),
        PortForwardKind::Dynamic => format!(
            "Port {port} listens on {place} of this computer: anyone who can reach it there \
             can use {session} as a proxy to anywhere it can reach."
        ),
        PortForwardKind::Remote => format!(
            "Port {port} asks {session} to listen on {place}: if its SSH server allows that \
             (GatewayPorts), anyone who can reach it there can connect to {destination} \
             from this side."
        ),
    })
}

/// The address to test for a local or dynamic forward's listener: the bind
/// address itself, or loopback for a wildcard bind. `None` when it names a
/// host rather than an address, which would take a DNS lookup on the UI
/// thread to resolve.
pub fn probe_address(forward: &PortForward) -> Option<IpAddr> {
    match reach(forward) {
        Reach::Loopback | Reach::AllInterfaces => {
            let bare = forward
                .bind_host()
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']');
            match bare.parse::<IpAddr>() {
                Ok(address) if address.is_loopback() => Some(address),
                Ok(address) if address.is_ipv6() => Some(IpAddr::from([0, 0, 0, 0, 0, 0, 0, 1])),
                _ => Some(IpAddr::from([127, 0, 0, 1])),
            }
        }
        Reach::Address(address) => address.parse().ok(),
    }
}

/// Where a forward listens, as its status line says it: the effective bind,
/// not the loopback address a wildcard bind is probed at. Saying
/// "127.0.0.1:8080" for a forward bound to every interface would hide the
/// very exposure the card warns about.
fn bound_at(forward: &PortForward, probed: IpAddr) -> String {
    let port = forward.bind_port();
    match reach(forward) {
        Reach::AllInterfaces => {
            let bare = forward
                .bind_host()
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']');
            match bare.parse::<IpAddr>() {
                Ok(address) => std::net::SocketAddr::new(address, port).to_string(),
                Err(_) => format!("every address, port {port}"),
            }
        }
        _ => std::net::SocketAddr::new(probed, port).to_string(),
    }
}

/// A forward's status line in the active-tunnels list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ForwardStatus {
    /// Its `ssh` has not been up long enough to tell.
    Connecting,
    /// Accepting connections at this address and port.
    Listening(String),
    /// Its `ssh` is up but nothing accepts connections there.
    NoListener(String),
    /// A remote forward the server accepted (standalone tunnels only).
    AcceptedByServer,
    /// A remote forward requested by a terminal session, whose `ssh` does
    /// not stop over a refused forward, so acceptance is unknown.
    Requested,
    /// Not checked: the bind names a host rather than an address.
    Unchecked,
    /// Its `ssh` has exited.
    Down,
    /// Added to the session after its tunnel started, so not carried yet.
    AwaitingRestart,
}

impl ForwardStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Connecting => "connecting\u{2026}".into(),
            Self::Listening(at) => format!("listening on {at}"),
            Self::NoListener(at) => format!("nothing listening on {at}"),
            Self::AcceptedByServer => "accepted by the server".into(),
            Self::Requested => "requested from the server".into(),
            Self::Unchecked => "up (listener not checked)".into(),
            Self::Down => "down".into(),
            Self::AwaitingRestart => "added since the tunnel started: restart to apply".into(),
        }
    }

    /// Whether the line reports a fault.
    pub fn is_fault(&self) -> bool {
        matches!(self, Self::NoListener(_) | Self::Down)
    }

    /// Whether the line reports a working forward.
    pub fn is_good(&self) -> bool {
        matches!(self, Self::Listening(_) | Self::AcceptedByServer)
    }
}

/// How the `ssh` carrying a forward is doing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Carrier {
    /// A standalone tunnel's `ssh`, up for this long. It runs with
    /// `ExitOnForwardFailure`.
    Tunnel(Duration),
    /// A terminal session's `ssh`, which is running.
    Terminal,
    /// The `ssh` has exited.
    Exited,
}

/// Whether the `ssh` started with `argv` carries `forward`: whether its
/// flag and spec appear as a pair, so a forward added to the session later
/// is told apart from one that failed.
pub fn carried_by(argv: &[String], forward: &PortForward) -> bool {
    let spec = forward.ssh_spec();
    argv.windows(2)
        .any(|pair| pair[0] == forward.ssh_flag() && pair[1] == spec)
}

/// The status of `forward` carried by `carrier`. `listening` is the result
/// of testing [`probe_address`], when there was one to test.
pub fn forward_status(
    forward: &PortForward,
    carrier: Carrier,
    listening: Option<bool>,
) -> ForwardStatus {
    if carrier == Carrier::Exited {
        return ForwardStatus::Down;
    }
    if matches!(carrier, Carrier::Tunnel(up) if up < SETTLE) {
        return ForwardStatus::Connecting;
    }
    if forward.kind() == PortForwardKind::Remote {
        return match carrier {
            Carrier::Tunnel(_) => ForwardStatus::AcceptedByServer,
            _ => ForwardStatus::Requested,
        };
    }
    let (Some(address), Some(listening)) = (probe_address(forward), listening) else {
        return ForwardStatus::Unchecked;
    };
    let at = bound_at(forward, address);
    if listening {
        ForwardStatus::Listening(at)
    } else {
        ForwardStatus::NoListener(at)
    }
}
