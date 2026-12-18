#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostKeyRecord {
    pub host: String,
    pub algorithm: String,
    pub fingerprint: String,
}

impl HostKeyRecord {
    pub fn new(
        host: impl Into<String>,
        algorithm: impl Into<String>,
        fingerprint: impl Into<String>,
    ) -> Self {
        Self {
            host: host.into(),
            algorithm: algorithm.into(),
            fingerprint: fingerprint.into(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HostKeyState {
    Known {
        record: HostKeyRecord,
    },
    Unknown {
        presented: HostKeyRecord,
    },
    Changed {
        known: HostKeyRecord,
        presented: HostKeyRecord,
    },
    Rejected {
        record: HostKeyRecord,
    },
}

impl HostKeyState {
    pub fn classify(known: Option<&HostKeyRecord>, presented: &HostKeyRecord) -> Self {
        if let Some(known) = known {
            if known == presented {
                return Self::Known {
                    record: known.clone(),
                };
            }

            return Self::Changed {
                known: known.clone(),
                presented: presented.clone(),
            };
        }

        Self::Unknown {
            presented: presented.clone(),
        }
    }

    pub fn default_decision(&self) -> HostKeyDecision {
        match self {
            Self::Known { .. } => HostKeyDecision::Allow,
            Self::Unknown { .. } => HostKeyDecision::PromptToTrust,
            Self::Changed { .. } => HostKeyDecision::BlockChangedKey,
            Self::Rejected { .. } => HostKeyDecision::BlockRejectedKey,
        }
    }

    pub fn apply_decision(self, decision: HostKeyDecision) -> Self {
        match (self, decision) {
            (Self::Unknown { presented }, HostKeyDecision::Reject) => {
                Self::Rejected { record: presented }
            }
            (Self::Unknown { presented }, HostKeyDecision::TrustPermanently) => {
                Self::Known { record: presented }
            }
            (state, _) => state,
        }
    }

    pub fn warning_message(&self) -> Option<String> {
        match self {
            Self::Changed { known, presented } => Some(format!(
                "REMOTE HOST IDENTIFICATION HAS CHANGED for {}. Known fingerprint: {}. Presented fingerprint: {}.",
                presented.host, known.fingerprint, presented.fingerprint
            )),
            Self::Unknown { presented } => Some(format!(
                "Unknown SSH host key for {}. Verify fingerprint {} before trusting this host.",
                presented.host, presented.fingerprint
            )),
            Self::Rejected { record } => Some(format!(
                "Rejected SSH host key for {} remains blocked. Fingerprint: {}.",
                record.host, record.fingerprint
            )),
            Self::Known { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostKeyDecision {
    Allow,
    PromptToTrust,
    TrustPermanently,
    Reject,
    BlockChangedKey,
    BlockRejectedKey,
}

impl HostKeyDecision {
    pub fn allows_connection(self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// One parsed `known_hosts` line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KnownHostEntry {
    /// Host pattern list, or "(hashed)" for `|1|...` entries.
    pub hosts: String,
    /// Key algorithm, e.g. `ssh-ed25519`.
    pub algorithm: String,
    /// OpenSSH-style `SHA256:...` fingerprint of the key.
    pub fingerprint: String,
    /// Marker such as `@cert-authority` or `@revoked`, if present.
    pub marker: Option<String>,
}

/// Parse the contents of an OpenSSH `known_hosts` file. Comment and
/// malformed lines are skipped; hashed hostnames are shown as "(hashed)".
pub fn parse_known_hosts(contents: &str) -> Vec<KnownHostEntry> {
    contents
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut fields = line.split_whitespace();
            let mut first = fields.next()?;
            let marker = if let Some(marker) = first.strip_prefix('@') {
                let marker = format!("@{marker}");
                first = fields.next()?;
                Some(marker)
            } else {
                None
            };
            let algorithm = fields.next()?.to_string();
            let key = fields.next()?;
            let hosts = if first.starts_with("|1|") {
                "(hashed)".to_string()
            } else {
                first.to_string()
            };
            Some(KnownHostEntry {
                hosts,
                algorithm,
                fingerprint: openssh_fingerprint(key)?,
                marker,
            })
        })
        .collect()
}

/// The `SHA256:...` fingerprint OpenSSH prints for a base64 public key.
pub fn openssh_fingerprint(key_base64: &str) -> Option<String> {
    let key = base64_decode(key_base64.as_bytes())?;
    let digest = sha256(&key);
    let mut encoded = base64_encode(&digest);
    // OpenSSH prints fingerprints without padding.
    while encoded.ends_with('=') {
        encoded.pop();
    }
    Some(format!("SHA256:{encoded}"))
}

fn base64_decode(input: &[u8]) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some((byte - b'A') as u32),
            b'a'..=b'z' => Some((byte - b'a') as u32 + 26),
            b'0'..=b'9' => Some((byte - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut output = Vec::with_capacity(input.len() / 4 * 3);
    let mut accumulator = 0u32;
    let mut bits = 0u32;
    for &byte in input {
        if byte.is_ascii_whitespace() || byte == b'=' {
            continue;
        }
        accumulator = (accumulator << 6) | value(byte)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push((accumulator >> bits) as u8);
        }
    }
    Some(output)
}

fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        output.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        output.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        output.push(if chunk.len() > 1 {
            ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    output
}

/// FIPS 180-4 SHA-256.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut message = data.to_vec();
    let bit_length = (data.len() as u64) * 8;
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());

    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(value);
        }
    }

    let mut digest = [0u8; 32];
    for (chunk, word) in digest.chunks_mut(4).zip(h) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    digest
}

/// Remove all non-hashed `known_hosts` lines whose host-pattern field
/// contains `host` (exact match against one comma-separated pattern,
/// including the `[host]:port` form for that host). Returns the new file
/// contents and how many lines were removed. Hashed (`|1|…`) entries
/// cannot be matched by name and are always preserved, as are comments,
/// blank lines, and every other entry - byte-for-byte.
pub fn remove_known_host(contents: &str, host: &str) -> (String, usize) {
    let host = host.trim();
    let mut kept = Vec::new();
    let mut removed = 0;
    for line in contents.lines() {
        if host.is_empty() || !known_hosts_line_matches(line, host) {
            kept.push(line);
        } else {
            removed += 1;
        }
    }
    let mut output = kept.join("\n");
    // Preserve the conventional trailing newline on non-empty files.
    if !output.is_empty() {
        output.push('\n');
    }
    (output, removed)
}

/// Whether a raw known_hosts line's host-pattern field matches `host`.
fn known_hosts_line_matches(line: &str, host: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }
    let mut fields = trimmed.split_whitespace();
    let mut patterns = match fields.next() {
        Some(first) => first,
        None => return false,
    };
    // Skip a @marker to reach the host-pattern field.
    if patterns.starts_with('@') {
        patterns = match fields.next() {
            Some(field) => field,
            None => return false,
        };
    }
    // Hashed hostnames cannot be matched by name.
    if patterns.starts_with("|1|") {
        return false;
    }
    let bracketed_prefix = format!("[{host}]:");
    patterns.split(',').any(|pattern| {
        pattern == host
            || (pattern.starts_with(&bracketed_prefix)
                && pattern.ends_with(|c: char| c.is_ascii_digit()))
    })
}

/// Parse `ssh-keyscan` output into presented host-key records. Lines are
/// `host algorithm base64key` (the host may be `[host]:port` when a
/// non-default port was scanned); comments and malformed lines are
/// skipped.
pub fn parse_keyscan_output(output: &str) -> Vec<HostKeyRecord> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut fields = line.split_whitespace();
            let host = fields.next()?;
            let algorithm = fields.next()?;
            let key = fields.next()?;
            Some(HostKeyRecord::new(
                host,
                algorithm,
                openssh_fingerprint(key)?,
            ))
        })
        .collect()
}

/// The known_hosts pattern that stores keys for `host` at `port`:
/// OpenSSH writes plain `host` for port 22 and `[host]:port` otherwise.
fn known_hosts_pattern(host: &str, port: u16) -> String {
    if port == 22 {
        host.to_string()
    } else {
        format!("[{host}]:{port}")
    }
}

/// Look up the stored key for `host`:`port` with `algorithm` in raw
/// known_hosts contents. Hashed entries cannot be matched by name.
pub fn lookup_known_host(
    contents: &str,
    host: &str,
    port: u16,
    algorithm: &str,
) -> Option<HostKeyRecord> {
    let wanted = known_hosts_pattern(host, port);
    contents.lines().find_map(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return None;
        }
        let mut fields = trimmed.split_whitespace();
        let mut patterns = fields.next()?;
        if patterns.starts_with('@') {
            patterns = fields.next()?;
        }
        if patterns.starts_with("|1|") {
            return None;
        }
        let entry_algorithm = fields.next()?;
        let key = fields.next()?;
        if entry_algorithm != algorithm || !patterns.split(',').any(|pattern| pattern == wanted) {
            return None;
        }
        Some(HostKeyRecord::new(
            &wanted,
            entry_algorithm,
            openssh_fingerprint(key)?,
        ))
    })
}

/// Classify every key `ssh-keyscan` presented for `host`:`port` against
/// the stored known_hosts entries: Known (match), Unknown (first
/// contact), or Changed (MITM warning / legitimate rekey). Pure over its
/// inputs so it is fully testable without a network.
pub fn preconnect_report(
    keyscan_output: &str,
    known_hosts_contents: &str,
    host: &str,
    port: u16,
) -> Vec<HostKeyState> {
    parse_keyscan_output(keyscan_output)
        .into_iter()
        .map(|mut presented| {
            // Normalize the presented host to the stored-pattern form so
            // Known-vs-Changed comparison is by algorithm + fingerprint.
            presented.host = known_hosts_pattern(host, port);
            let known = lookup_known_host(known_hosts_contents, host, port, &presented.algorithm);
            HostKeyState::classify(known.as_ref(), &presented)
        })
        .collect()
}

/// The verdict for a whole pre-connect report: block when a presented key
/// contradicts a stored one, allow otherwise.
///
/// This deliberately does *not* block on `Unknown`, even though
/// [`HostKeyState::default_decision`] returns `PromptToTrust` for a single
/// unknown key. [`lookup_known_host`] cannot match hashed (`|1|`) known_hosts
/// entries, and `HashKnownHosts yes` is the default on Debian and Ubuntu — so
/// on those systems a host the user has trusted for years still classifies as
/// `Unknown`. Refusing on `Unknown` would lock those users out of every host
/// they own, and nothing available here can tell "never seen" apart from
/// "seen, but stored hashed".
///
/// `Changed` is a different kind of claim. It requires a readable stored entry
/// that disagrees with what the host presented, so it is positive evidence
/// rather than an absence of evidence. That is the case worth blocking on, and
/// OpenSSH refuses it too — this gate only says so in OpenXterm's own words,
/// before a process is spawned, instead of leaving the user to read ssh's
/// output in a terminal pane.
pub fn preconnect_decision(report: &[HostKeyState]) -> HostKeyDecision {
    report
        .iter()
        .find_map(|state| match state {
            HostKeyState::Changed { .. } => Some(HostKeyDecision::BlockChangedKey),
            HostKeyState::Rejected { .. } => Some(HostKeyDecision::BlockRejectedKey),
            HostKeyState::Known { .. } | HostKeyState::Unknown { .. } => None,
        })
        .unwrap_or(HostKeyDecision::Allow)
}

/// The warnings from the states that block a connect, for display. Empty when
/// [`preconnect_decision`] allows the connect.
pub fn blocking_warnings(report: &[HostKeyState]) -> Vec<String> {
    report
        .iter()
        .filter(|state| {
            matches!(
                state,
                HostKeyState::Changed { .. } | HostKeyState::Rejected { .. }
            )
        })
        .filter_map(HostKeyState::warning_message)
        .collect()
}

/// The argv for a bounded `ssh-keyscan` of `host`:`port` (4-second
/// connect timeout). The host comes from a validated saved session and
/// is passed as its own argv element.
pub fn keyscan_argv(host: &str, port: u16) -> Vec<String> {
    vec![
        "ssh-keyscan".to_string(),
        "-T".to_string(),
        "4".to_string(),
        "-p".to_string(),
        port.to_string(),
        // Ends the options, as for ssh: a host of `-f/some/file` would
        // otherwise be read as one. The scan runs before connecting, so it
        // can see a host that has not been through session validation.
        "--".to_string(),
        host.to_string(),
    ]
}

/// Parse `ssh-keyscan` output into `(algorithm, base64_key)` pairs, for
/// writing a trusted first-contact key into known_hosts.
pub fn parse_keyscan_keys(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut fields = line.split_whitespace();
            let _host = fields.next()?;
            let algorithm = fields.next()?;
            let key = fields.next()?;
            // Only well-formed keys (decodable base64) are trustable.
            openssh_fingerprint(key)?;
            Some((algorithm.to_string(), key.to_string()))
        })
        .collect()
}

/// Append a trusted host key to known_hosts contents, returning the new
/// contents - or `None` when an entry for the same pattern and algorithm
/// already exists (nothing to add). The stored pattern follows OpenSSH
/// convention: plain `host` for port 22, `[host]:port` otherwise.
pub fn append_known_host(
    contents: &str,
    host: &str,
    port: u16,
    algorithm: &str,
    key_base64: &str,
) -> Option<String> {
    if lookup_known_host(contents, host, port, algorithm).is_some() {
        return None;
    }
    let pattern = known_hosts_pattern(host, port);
    let mut updated = contents.to_string();
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(&format!("{pattern} {algorithm} {key_base64}\n"));
    Some(updated)
}
