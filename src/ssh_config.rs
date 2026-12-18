//! Minimal parser for an OpenSSH client config (`~/.ssh/config`), mapping
//! concrete `Host` aliases to importable [`SessionProfile`]s.
//!
//! This is deliberately a pragmatic subset: it handles the keywords that
//! map cleanly onto a saved session (HostName, User, Port, IdentityFile,
//! ProxyJump, ForwardAgent, ForwardX11[Trusted], Compression). Wildcard or
//! negated `Host` patterns and `Match` blocks are skipped, and `Include`
//! directives are not followed. SSH's "first value wins" rule is honored
//! per keyword within a block.

use crate::sessions::{AuthMethod, SessionProfile, X11ForwardingMode};

/// Parse SSH client config `contents` into one profile per concrete `Host`
/// alias. `default_user` (typically the local login name) fills entries
/// that do not set an explicit `User`, matching ssh's own default.
pub fn parse_ssh_config(contents: &str, default_user: &str) -> Vec<SessionProfile> {
    let mut profiles = Vec::new();
    let mut current: Option<Draft> = None;

    let flush = |draft: Option<Draft>, out: &mut Vec<SessionProfile>| {
        if let Some(profile) = draft.and_then(|draft| draft.into_profile(default_user)) {
            out.push(profile);
        }
    };

    for raw in contents.lines() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let (keyword, value) = split_kv(line);
        match keyword.to_ascii_lowercase().as_str() {
            "host" => {
                flush(current.take(), &mut profiles);
                // The first pattern that is not a wildcard/negation becomes
                // the alias; a block of only wildcards yields no session.
                current = value
                    .split_whitespace()
                    .find(|pattern| !pattern.contains(['*', '?', '!']))
                    .map(|alias| Draft::new(alias.to_string()));
            }
            // Match blocks are conditional; do not attribute their settings
            // to any host.
            "match" => flush(current.take(), &mut profiles),
            other => {
                if let Some(draft) = current.as_mut() {
                    draft.apply(other, value);
                }
            }
        }
    }
    flush(current.take(), &mut profiles);
    profiles
}

/// Accumulated keywords for one `Host` block (first value wins per field).
#[derive(Default)]
struct Draft {
    alias: String,
    hostname: Option<String>,
    user: Option<String>,
    port: Option<u16>,
    identity_file: Option<String>,
    proxy_jump: Option<String>,
    forward_agent: Option<bool>,
    compression: Option<bool>,
    forward_x11: Option<bool>,
    forward_x11_trusted: Option<bool>,
}

impl Draft {
    fn new(alias: String) -> Self {
        Self {
            alias,
            ..Self::default()
        }
    }

    fn apply(&mut self, keyword: &str, value: &str) {
        let value = value.trim().trim_matches('"');
        if value.is_empty() {
            return;
        }
        match keyword {
            "hostname" => set_once(&mut self.hostname, value.to_string()),
            "user" => set_once(&mut self.user, value.to_string()),
            "port" => {
                if let Ok(port) = value.parse::<u16>() {
                    set_once(&mut self.port, port);
                }
            }
            // Only the first identity file maps onto the single slot.
            "identityfile" => set_once(&mut self.identity_file, expand_home(value)),
            "proxyjump" => set_once(&mut self.proxy_jump, value.to_string()),
            "forwardagent" => set_once(&mut self.forward_agent, parse_bool(value)),
            "compression" => set_once(&mut self.compression, parse_bool(value)),
            "forwardx11" => set_once(&mut self.forward_x11, parse_bool(value)),
            "forwardx11trusted" => set_once(&mut self.forward_x11_trusted, parse_bool(value)),
            _ => {}
        }
    }

    fn into_profile(self, default_user: &str) -> Option<SessionProfile> {
        let host = self.hostname.unwrap_or_else(|| self.alias.clone());
        if host.trim().is_empty() {
            return None;
        }
        let username = self
            .user
            .filter(|user| !user.trim().is_empty())
            .unwrap_or_else(|| default_user.to_string());
        if username.trim().is_empty() {
            // Without a username the profile cannot be validated/connected.
            return None;
        }

        let auth_method = if self.identity_file.is_some() {
            AuthMethod::IdentityFile
        } else {
            AuthMethod::Agent
        };
        let x11_forwarding = if self.forward_x11_trusted == Some(true) {
            Some(X11ForwardingMode::Trusted)
        } else if self.forward_x11 == Some(true) {
            Some(X11ForwardingMode::Untrusted)
        } else {
            None
        };
        let jump_host = self
            .proxy_jump
            .as_deref()
            .and_then(|spec| parse_jump(spec, default_user))
            .map(Box::new);

        Some(SessionProfile {
            name: self.alias,
            host,
            port: self.port.unwrap_or(22),
            username,
            auth_method,
            identity_file: self.identity_file,
            agent_forwarding: self.forward_agent.unwrap_or(false),
            compression: self.compression.unwrap_or(false),
            x11_forwarding,
            jump_host,
            ..SessionProfile::default()
        })
    }
}

/// Parse a `ProxyJump` spec (`[user@]host[:port]`, first hop only) into a
/// minimal jump session. Returns `None` for an empty spec or `none`.
fn parse_jump(spec: &str, default_user: &str) -> Option<SessionProfile> {
    let spec = spec.split(',').next()?.trim();
    if spec.is_empty() || spec.eq_ignore_ascii_case("none") {
        return None;
    }
    let (user, rest) = match spec.split_once('@') {
        Some((user, rest)) => (user.to_string(), rest),
        None => (default_user.to_string(), spec),
    };
    let (host, port) = match rest.rsplit_once(':') {
        Some((host, port)) => (host.to_string(), port.parse::<u16>().unwrap_or(22)),
        None => (rest.to_string(), 22),
    };
    if host.trim().is_empty() || user.trim().is_empty() {
        return None;
    }
    Some(SessionProfile::ssh(format!("{host} (jump)"), host, user).with_port(port))
}

fn set_once<T>(slot: &mut Option<T>, value: T) {
    if slot.is_none() {
        *slot = Some(value);
    }
}

fn parse_bool(value: &str) -> bool {
    value.eq_ignore_ascii_case("yes")
}

/// Expand a leading `~/` to `$HOME` for identity-file paths.
fn expand_home(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return std::path::Path::new(&home)
                .join(rest)
                .to_string_lossy()
                .into_owned();
        }
    }
    path.to_string()
}

/// Drop a `#` comment, keeping everything before it.
fn strip_comment(line: &str) -> &str {
    match line.find('#') {
        Some(index) => &line[..index],
        None => line,
    }
}

/// Split a config line into `(keyword, value)`, accepting both
/// `Keyword Value` and `Keyword=Value` (with optional surrounding spaces).
fn split_kv(line: &str) -> (&str, &str) {
    let line = line.trim();
    match line.find(|c: char| c.is_whitespace() || c == '=') {
        Some(index) => {
            let key = &line[..index];
            let rest = line[index..].trim_start_matches(|c: char| c.is_whitespace() || c == '=');
            (key, rest.trim())
        }
        None => (line, ""),
    }
}
