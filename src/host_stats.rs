//! Live host metrics for the status bar, for a remote session or for this
//! machine.
//!
//! A background [`HostStatsPoller`] runs a single, self-contained POSIX-sh
//! command, captures its stdout, and parses it with the pure [`parse_stats`]
//! function. Metrics are Linux/`/proc`-based; anything unavailable on the
//! target simply stays `None` and shows as a placeholder.
//!
//! The *command* differs by [`StatsTarget`] and nothing else does:
//!
//! - **Remote**: an `ssh` client of the session's shared connection
//!   ([`SshCommand::shared_client`]) with `BatchMode=yes` and a short
//!   `ConnectTimeout`, so it can never prompt or hang, costs no handshake, and
//!   never touches the interactive session. It polls only while the session
//!   is connected.
//! - **Local**: `sh -c` on [`STATS_SCRIPT`] directly. The script was always
//!   local-capable — it reads `/proc` and shells out to `hostname`, `who`,
//!   `ss` and `df`, none of which care where they run — so the local path is
//!   the remote one minus the network, the authentication and the timeout,
//!   which is why it is also the cheaper of the two.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::ssh::SshCommand;

/// The remote command: emit `key value` lines, tolerating missing tools, and
/// take two `/proc` samples 0.3s apart so CPU and network rates can be
/// computed. Kept to one string so it runs as a single `ssh host <cmd>`.
pub const STATS_SCRIPT: &str = r#"export LC_ALL=C 2>/dev/null
echo "host $(hostname 2>/dev/null)"
echo "uptime_s $(cut -d. -f1 /proc/uptime 2>/dev/null)"
echo "proc $(ls -d /proc/[0-9]* 2>/dev/null | wc -l)"
echo "fds $(cut -f1 /proc/sys/fs/file-nr 2>/dev/null)"
echo "users $(who 2>/dev/null | wc -l)"
echo "clients $(ss -H -t state established 2>/dev/null | wc -l)"
echo "mem_total_kb $(awk '/^MemTotal:/{print $2}' /proc/meminfo 2>/dev/null)"
echo "mem_avail_kb $(awk '/^MemAvailable:/{print $2}' /proc/meminfo 2>/dev/null)"
echo "disk_root $(df -P -B1 / 2>/dev/null | awk 'NR==2{print $3" "$2}')"
echo "nfs $(df -P -t nfs -t nfs4 2>/dev/null | awk 'NR>1' | wc -l)"
c1=$(awk '/^cpu /{print $2+$3+$4+$5+$6+$7+$8" "$5}' /proc/stat 2>/dev/null)
n1=$(awk 'NR>2{rx+=$2; tx+=$10} END{print rx" "tx}' /proc/net/dev 2>/dev/null)
sleep 0.3
c2=$(awk '/^cpu /{print $2+$3+$4+$5+$6+$7+$8" "$5}' /proc/stat 2>/dev/null)
n2=$(awk 'NR>2{rx+=$2; tx+=$10} END{print rx" "tx}' /proc/net/dev 2>/dev/null)
echo "cpu_samples $c1 $c2"
echo "net_samples $n1 $n2""#;

/// Whose metrics the status bar is showing.
///
/// The bar used to exist only for a remote session, and a local terminal got
/// nothing at all — not because local metrics are unwanted but because the
/// collector was written around `ssh`. This is the distinction that was
/// missing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StatsTarget {
    /// This machine. No network, no authentication, no timeout.
    Local,
    /// A saved session, polled over its own SSH parameters.
    Remote(String),
}

impl StatsTarget {
    /// The saved session this target names, or `None` for the local machine.
    pub fn session(&self) -> Option<&str> {
        match self {
            Self::Local => None,
            Self::Remote(session) => Some(session),
        }
    }
}

/// What the status bar should do for the pane that is showing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatsPlan {
    pub target: StatsTarget,
    /// Whether a poller may run for this target.
    ///
    /// `false` still draws the bar — with placeholders — because the endpoint
    /// and the metric names are worth showing even when the values cannot be
    /// gathered. Hiding the bar instead would read as "this session has no
    /// stats" rather than "these stats need a different auth method".
    pub pollable: bool,
}

/// Decide what the bar shows for the active pane.
///
/// `origin` is the active pane's own origin (`None` when the active tab is not
/// a terminal at all), and `auth` the auth method of the session it names.
///
/// `session_live` says whether the session's terminal is still connected; it
/// matters only for a remote pane.
///
/// Three rules:
///
/// - A local pane is polled locally. It has no session and needs no
///   credentials, so it is always pollable.
/// - A **password-authenticated** remote session is not pollable. The stats
///   connection is deliberately non-interactive (`BatchMode=yes`), so it
///   cannot answer a password prompt; polling it would fail every interval and
///   the failures would be invisible.
/// - A remote session that has **ended** is not pollable. Polls ride its
///   shared connection; without one, each would be a fresh sign-in.
pub fn stats_plan(
    origin: Option<&crate::workspace_state::TabOrigin>,
    auth: Option<crate::sessions::AuthMethod>,
    session_live: bool,
) -> Option<StatsPlan> {
    use crate::workspace_state::TabOrigin;

    match origin? {
        TabOrigin::Local { .. } => Some(StatsPlan {
            target: StatsTarget::Local,
            pollable: true,
        }),
        TabOrigin::Session { name } | TabOrigin::Sftp { name } => Some(StatsPlan {
            target: StatsTarget::Remote(name.clone()),
            // Only while the session is connected. Polling goes over the
            // session's shared connection; once the session has ended, every
            // poll would be a fresh sign-in nobody asked for.
            pollable: session_live && auth != Some(crate::sessions::AuthMethod::Password),
        }),
    }
}

/// Parsed, display-ready host metrics. A `None` field renders as a
/// placeholder in the status bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostStats {
    pub host: Option<String>,
    pub cpu: Option<String>,
    pub ram: Option<String>,
    pub net_up: Option<String>,
    pub net_down: Option<String>,
    pub clients: Option<String>,
    pub processes: Option<String>,
    pub fds: Option<String>,
    pub uptime: Option<String>,
    pub users: Option<String>,
    pub disk: Option<String>,
    pub nfs: Option<String>,
}

/// Parse the [`STATS_SCRIPT`] output into display-ready metric strings.
pub fn parse_stats(raw: &str) -> HostStats {
    let mut stats = HostStats::default();
    for line in raw.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once(' ') else {
            continue;
        };
        let value = value.trim();
        match key {
            "host" if !value.is_empty() => stats.host = Some(value.to_string()),
            "uptime_s" => stats.uptime = value.parse::<u64>().ok().map(format_uptime),
            "proc" => stats.processes = non_empty(value),
            "fds" => stats.fds = non_empty(value),
            "users" => stats.users = non_empty(value),
            "clients" => stats.clients = non_empty(value),
            "mem_total_kb" => stats.ram = memory_from(&stats, value),
            "mem_avail_kb" => stats.ram = memory_with_avail(&stats, value),
            "disk_root" => stats.disk = disk_usage(value),
            "nfs" => stats.nfs = non_empty(value),
            "cpu_samples" => stats.cpu = cpu_percent(value),
            "net_samples" => {
                let (up, down) = net_rates(value);
                stats.net_up = up;
                stats.net_down = down;
            }
            _ => {}
        }
    }
    stats
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

/// Stash MemTotal until MemAvailable arrives (kept in the `ram` slot as a raw
/// total marker); superseded by [`memory_with_avail`].
fn memory_from(_stats: &HostStats, total_kb: &str) -> Option<String> {
    total_kb.parse::<u64>().ok().map(|kb| format!("total:{kb}"))
}

/// Combine the stashed MemTotal with MemAvailable into "used / total (pct%)".
fn memory_with_avail(stats: &HostStats, avail_kb: &str) -> Option<String> {
    let total_kb = stats
        .ram
        .as_deref()
        .and_then(|marker| marker.strip_prefix("total:"))
        .and_then(|kb| kb.parse::<u64>().ok())?;
    let avail_kb = avail_kb.parse::<u64>().ok()?;
    if total_kb == 0 {
        return None;
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let pct = (used_kb as f64 / total_kb as f64 * 100.0).round() as u64;
    Some(format!(
        "{} / {} ({pct}%)",
        format_bytes(used_kb * 1024),
        format_bytes(total_kb * 1024)
    ))
}

/// "used total" bytes -> "used / total (pct%)".
fn disk_usage(value: &str) -> Option<String> {
    let mut parts = value.split_whitespace();
    let used: u64 = parts.next()?.parse().ok()?;
    let total: u64 = parts.next()?.parse().ok()?;
    if total == 0 {
        return None;
    }
    let pct = (used as f64 / total as f64 * 100.0).round() as u64;
    Some(format!(
        "{} / {} ({pct}%)",
        format_bytes(used),
        format_bytes(total)
    ))
}

/// "T1 I1 T2 I2" jiffie totals/idles -> busy percentage.
fn cpu_percent(value: &str) -> Option<String> {
    let nums: Vec<u64> = value
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [t1, i1, t2, i2] = nums.as_slice() else {
        return None;
    };
    let total = t2.checked_sub(*t1)?;
    if total == 0 {
        return Some("0%".to_string());
    }
    let idle = i2.saturating_sub(*i1);
    let busy = total.saturating_sub(idle);
    let pct = (busy as f64 / total as f64 * 100.0).round() as u64;
    Some(format!("{pct}%"))
}

/// "rx1 tx1 rx2 tx2" byte counters -> (upload, download) rate strings over
/// the fixed 0.3s sample window.
fn net_rates(value: &str) -> (Option<String>, Option<String>) {
    let nums: Vec<u64> = value
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .unwrap_or_default();
    let [rx1, tx1, rx2, tx2] = nums.as_slice() else {
        return (None, None);
    };
    let dt = 0.3_f64;
    let up = (tx2.saturating_sub(*tx1) as f64 / dt).round() as u64;
    let down = (rx2.saturating_sub(*rx1) as f64 / dt).round() as u64;
    (
        Some(format!("{}/s", format_bytes(up))),
        Some(format!("{}/s", format_bytes(down))),
    )
}

/// Human-readable byte size (binary units).
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Seconds of uptime -> compact "Nd Nh Nm".
pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

/// Build the `(program, args)` for a one-shot stats run over the session's
/// own SSH parameters, injecting non-interactive options before the host so
/// it fails fast instead of prompting or hanging.
pub fn stats_command(base: &SshCommand) -> (String, Vec<String>) {
    // base.argv() == ["ssh", <options...>, "--", "user@host"].
    let mut args: Vec<String> = base.argv()[1..].to_vec();
    let host = crate::ssh::take_destination(&mut args);
    args.push("-o".to_string());
    args.push("BatchMode=yes".to_string());
    args.push("-o".to_string());
    args.push("ConnectTimeout=5".to_string());
    crate::ssh::push_destination(&mut args, host);
    args.push(STATS_SCRIPT.to_string());
    (base.program().to_string(), args)
}

/// Build the `(program, args)` for a one-shot stats run on this machine.
///
/// A fixed argv: `sh`, `-c`, and the script as one argument. Nothing is
/// interpolated into it and no part of it comes from user input, so there is
/// no injection surface to escape — the same property the SSH form gets from
/// `SshCommand`, reached differently.
pub fn local_stats_command() -> (String, Vec<String>) {
    (
        "sh".to_string(),
        vec!["-c".to_string(), STATS_SCRIPT.to_string()],
    )
}

/// Polls a host's metrics on a background thread until dropped.
pub struct HostStatsPoller {
    target: StatsTarget,
    latest: Arc<Mutex<Option<HostStats>>>,
    stop: Arc<AtomicBool>,
}

impl HostStatsPoller {
    /// Start polling a remote `session` over its own SSH parameters.
    pub fn start(session: String, command: &SshCommand, interval: Duration) -> Self {
        let (program, args) = stats_command(command);
        Self::spawn(StatsTarget::Remote(session), program, args, interval)
    }

    /// Start polling this machine.
    ///
    /// Same loop, same script, same parser — only the command differs, which
    /// is the whole reason local metrics cost so little to add.
    pub fn start_local(interval: Duration) -> Self {
        let (program, args) = local_stats_command();
        Self::spawn(StatsTarget::Local, program, args, interval)
    }

    /// The thread both constructors share.
    fn spawn(target: StatsTarget, program: String, args: Vec<String>, interval: Duration) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_latest = Arc::clone(&latest);
        let thread_stop = Arc::clone(&stop);
        thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                if let Ok(output) = Command::new(&program).args(&args).output() {
                    if output.status.success() {
                        let raw = String::from_utf8_lossy(&output.stdout);
                        let parsed = parse_stats(&raw);
                        if let Ok(mut slot) = thread_latest.lock() {
                            *slot = Some(parsed);
                        }
                    }
                }
                // Sleep in small slices so a stop request is honored promptly.
                let mut waited = Duration::ZERO;
                while waited < interval && !thread_stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(100));
                    waited += Duration::from_millis(100);
                }
            }
        });
        Self {
            target,
            latest,
            stop,
        }
    }

    /// What this poller is following. Compared against the active pane's plan
    /// to decide whether the poller has to be restarted — a `StatsTarget`
    /// rather than a session name so that `Local` cannot collide with a saved
    /// session that happens to be named after it.
    pub fn target(&self) -> &StatsTarget {
        &self.target
    }

    /// The most recent successfully-parsed stats, if any.
    pub fn latest(&self) -> Option<HostStats> {
        self.latest.lock().ok().and_then(|slot| slot.clone())
    }
}

impl Drop for HostStatsPoller {
    fn drop(&mut self) {
        // Signal the thread to exit; it is detached and ends within one
        // 100ms slice (or when its current command finishes -- for the remote
        // form that is bounded by ConnectTimeout, and the local form returns
        // in the 0.3s its two /proc samples take).
        self.stop.store(true, Ordering::Relaxed);
    }
}
