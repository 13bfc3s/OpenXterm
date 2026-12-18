use openxterm::host_keys::{HostKeyDecision, HostKeyRecord, HostKeyState};

#[test]
fn unknown_host_key_requires_explicit_user_trust_before_connection() {
    let presented = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:new");

    let state = HostKeyState::classify(None, &presented);
    let decision = state.default_decision();

    assert_eq!(state, HostKeyState::Unknown { presented });
    assert_eq!(decision, HostKeyDecision::PromptToTrust);
    assert!(!decision.allows_connection());
}

#[test]
fn matching_known_host_key_allows_connection_without_warning() {
    let known = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:stable");
    let presented = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:stable");

    let state = HostKeyState::classify(Some(&known), &presented);
    let decision = state.default_decision();

    assert_eq!(state, HostKeyState::Known { record: known });
    assert_eq!(decision, HostKeyDecision::Allow);
    assert!(decision.allows_connection());
}

#[test]
fn changed_host_key_blocks_connection_and_names_both_fingerprints() {
    let known = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:old");
    let presented = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:new");

    let state = HostKeyState::classify(Some(&known), &presented);
    let decision = state.default_decision();
    let warning = state.warning_message().expect("changed key should warn");

    assert_eq!(state, HostKeyState::Changed { known, presented });
    assert_eq!(decision, HostKeyDecision::BlockChangedKey);
    assert!(!decision.allows_connection());
    assert!(warning.contains("api.internal"));
    assert!(warning.contains("REMOTE HOST IDENTIFICATION HAS CHANGED"));
    assert!(warning.contains("SHA256:old"));
    assert!(warning.contains("SHA256:new"));
}

#[test]
fn rejecting_an_unknown_host_key_persists_a_blocking_rejected_state() {
    let presented = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:new");
    let state = HostKeyState::classify(None, &presented);

    let rejected = state.apply_decision(HostKeyDecision::Reject);
    let warning = rejected
        .warning_message()
        .expect("rejected key should warn");

    assert_eq!(rejected, HostKeyState::Rejected { record: presented });
    assert_eq!(
        rejected.default_decision(),
        HostKeyDecision::BlockRejectedKey
    );
    assert!(!rejected.default_decision().allows_connection());
    assert!(warning.contains("Rejected SSH host key"));
    assert!(warning.contains("SHA256:new"));
}

#[test]
fn trusting_unknown_key_promotes_to_known_but_changed_key_cannot_be_silently_downgraded() {
    let old = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:old");
    let new = HostKeyRecord::new("api.internal", "ssh-ed25519", "SHA256:new");

    let trusted =
        HostKeyState::classify(None, &new).apply_decision(HostKeyDecision::TrustPermanently);
    let still_changed =
        HostKeyState::classify(Some(&old), &new).apply_decision(HostKeyDecision::TrustPermanently);

    assert_eq!(
        trusted,
        HostKeyState::Known {
            record: new.clone()
        }
    );
    assert_eq!(trusted.default_decision(), HostKeyDecision::Allow);
    assert_eq!(
        still_changed,
        HostKeyState::Changed {
            known: old,
            presented: new,
        }
    );
    assert_eq!(
        still_changed.default_decision(),
        HostKeyDecision::BlockChangedKey
    );
}

#[test]
fn openssh_fingerprint_matches_the_reference_implementation() {
    use openxterm::host_keys::openssh_fingerprint;

    // github.com's published ed25519 host key and its documented
    // fingerprint (https://docs.github.com/en/authentication).
    let key = "AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl";
    assert_eq!(
        openssh_fingerprint(key).as_deref(),
        Some("SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU")
    );

    // Invalid base64 is rejected rather than fingerprinted.
    assert_eq!(openssh_fingerprint("!!!"), None);
}

#[test]
fn known_hosts_parsing_handles_markers_hashes_and_noise() {
    use openxterm::host_keys::parse_known_hosts;

    let contents = "\
# comment line
github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl
|1|hashed+salt|hashed+host= ssh-rsa AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl
@revoked bad.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl
malformed-line-without-key
";
    let entries = parse_known_hosts(contents);

    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].hosts, "github.com");
    assert_eq!(entries[0].algorithm, "ssh-ed25519");
    assert!(entries[0].fingerprint.starts_with("SHA256:"));
    assert_eq!(entries[0].marker, None);
    assert_eq!(entries[1].hosts, "(hashed)");
    assert_eq!(entries[2].marker.as_deref(), Some("@revoked"));
    assert_eq!(entries[2].hosts, "bad.example.com");
}

#[test]
fn remove_known_host_deletes_matching_lines_and_preserves_the_rest() {
    use openxterm::host_keys::remove_known_host;

    let contents = "\
# comment stays
web1.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
web1.example.com,web1 ecdsa-sha2-nistp256 AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
[web1.example.com]:2222 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
other.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
@revoked bad.example.com ssh-rsa AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
|1|hashhashhash=|morehash= ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
";

    let (updated, removed) = remove_known_host(contents, "web1.example.com");
    // Plain, comma-listed, and [host]:port entries for the host go away.
    assert_eq!(removed, 3);
    assert!(!updated.contains("web1.example.com"));
    // Comments, other hosts, markers, and hashed lines are untouched.
    assert!(updated.contains("# comment stays"));
    assert!(updated.contains("other.example.com"));
    assert!(updated.contains("@revoked bad.example.com"));
    assert!(updated.contains("|1|hashhashhash"));
    assert!(updated.ends_with('\n'));

    // A marker line matching the host is also removed.
    let (updated, removed) = remove_known_host(&updated, "bad.example.com");
    assert_eq!(removed, 1);
    assert!(!updated.contains("bad.example.com"));

    // No match, blank host: nothing changes.
    assert_eq!(remove_known_host(&updated, "missing.example.com").1, 0);
    assert_eq!(remove_known_host(&updated, "  ").1, 0);
}

#[test]
fn preconnect_report_classifies_known_unknown_and_changed_keys() {
    use openxterm::host_keys::{preconnect_report, HostKeyState};

    const KEY_A: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph";
    const KEY_B: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIL5UdssdCSindPQIJcaSAfhkbCAWEwyoCkGXPQ5nCPCC";

    // Match: the scanned key equals the stored one.
    let known = format!("web.example.com ssh-ed25519 {KEY_A}\n");
    let scanned = format!("web.example.com ssh-ed25519 {KEY_A}\n");
    let report = preconnect_report(&scanned, &known, "web.example.com", 22);
    assert_eq!(report.len(), 1);
    assert!(matches!(report[0], HostKeyState::Known { .. }));

    // First contact: nothing stored for the host.
    let report = preconnect_report(&scanned, "", "web.example.com", 22);
    assert!(matches!(report[0], HostKeyState::Unknown { .. }));

    // Changed: the scanned key differs from the stored one - the MITM /
    // rekey warning case, with both fingerprints in the message.
    let scanned_changed = format!("web.example.com ssh-ed25519 {KEY_B}\n");
    let report = preconnect_report(&scanned_changed, &known, "web.example.com", 22);
    assert!(matches!(report[0], HostKeyState::Changed { .. }));
    assert!(report[0]
        .warning_message()
        .is_some_and(|message| message.contains("HAS CHANGED")));

    // Non-default ports use the [host]:port stored pattern on both sides.
    let known_port = format!("[web.example.com]:2222 ssh-ed25519 {KEY_A}\n");
    let scanned_port = format!("[web.example.com]:2222 ssh-ed25519 {KEY_A}\n");
    let report = preconnect_report(&scanned_port, &known_port, "web.example.com", 2222);
    assert!(matches!(report[0], HostKeyState::Known { .. }));

    // Comments and malformed lines are ignored; empty scan yields an
    // empty report.
    assert!(preconnect_report("# comment\nnot-a-line\n", &known, "web.example.com", 22).is_empty());
}

#[test]
fn keyscan_argv_is_bounded_and_structured() {
    use openxterm::host_keys::keyscan_argv;

    assert_eq!(
        keyscan_argv("web.example.com", 2222),
        vec![
            "ssh-keyscan",
            "-T",
            "4",
            "-p",
            "2222",
            "--",
            "web.example.com"
        ]
    );
    // A host that looks like an option stays the host.
    assert_eq!(
        keyscan_argv("-f/etc/passwd", 22).last().map(String::as_str),
        Some("-f/etc/passwd")
    );
    assert_eq!(keyscan_argv("-f/etc/passwd", 22)[5], "--");
}

#[test]
fn trusting_a_first_contact_key_appends_once_and_then_matches() {
    use openxterm::host_keys::{
        append_known_host, lookup_known_host, parse_keyscan_keys, preconnect_report, HostKeyState,
    };

    const KEY: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph";
    let scan = format!("web.example.com ssh-ed25519 {KEY}\n# comment\nbad-line\n");

    // The scan parses into trustable (algorithm, key) pairs.
    let keys = parse_keyscan_keys(&scan);
    assert_eq!(keys, vec![("ssh-ed25519".to_string(), KEY.to_string())]);

    // Appending to an empty file writes the plain-host pattern with a
    // trailing newline and becomes findable.
    let contents = append_known_host("", "web.example.com", 22, "ssh-ed25519", KEY)
        .expect("first append succeeds");
    assert_eq!(contents, format!("web.example.com ssh-ed25519 {KEY}\n"));
    assert!(lookup_known_host(&contents, "web.example.com", 22, "ssh-ed25519").is_some());

    // The same key is not appended twice.
    assert!(append_known_host(&contents, "web.example.com", 22, "ssh-ed25519", KEY).is_none());

    // A file missing its trailing newline gains one before the new entry.
    let ragged = "other.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIL5UdssdCSindPQIJcaSAfhkbCAWEwyoCkGXPQ5nCPCC";
    let appended = append_known_host(ragged, "web.example.com", 2222, "ssh-ed25519", KEY)
        .expect("append to ragged file");
    assert!(appended.contains(&format!("\n[web.example.com]:2222 ssh-ed25519 {KEY}\n")));

    // After trusting, a re-scan classifies as a green match.
    let report = preconnect_report(&scan, &contents, "web.example.com", 22);
    assert!(matches!(report[0], HostKeyState::Known { .. }));
}

/// A changed key must stop the connect. This is the verdict nothing composed
/// before: the scan classified and displayed, and Connect never asked.
#[test]
fn a_changed_key_blocks_the_connect() {
    use openxterm::host_keys::{blocking_warnings, preconnect_decision, preconnect_report};

    let stored = "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGtrusted00000000000000000000000000000000000
";
    // The host now presents a different key under the same algorithm.
    let scanned = "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGdifferent00000000000000000000000000000000
";

    let report = preconnect_report(scanned, stored, "app.example.com", 22);
    assert!(!report.is_empty(), "the scan should have produced a state");

    let decision = preconnect_decision(&report);
    assert!(
        !decision.allows_connection(),
        "a changed key must not be allowed through, got {decision:?}"
    );

    let warnings = blocking_warnings(&report);
    assert!(
        warnings.iter().any(|warning| warning.contains("CHANGED")),
        "the refusal should name the change, got {warnings:?}"
    );
}

/// A key that matches what is stored is allowed, with nothing to warn about.
#[test]
fn a_matching_key_allows_the_connect() {
    use openxterm::host_keys::{blocking_warnings, preconnect_decision, preconnect_report};

    let key = "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGtrusted00000000000000000000000000000000000
";
    let report = preconnect_report(key, key, "app.example.com", 22);

    assert!(preconnect_decision(&report).allows_connection());
    assert!(blocking_warnings(&report).is_empty());
}

/// The constraint that shapes this whole gate: `HashKnownHosts yes` is the
/// default on Debian and Ubuntu, and a hashed entry cannot be matched by name,
/// so a host trusted for years still classifies as Unknown. Blocking on
/// Unknown would lock those users out of every host they own, and nothing here
/// can tell "never seen" from "seen, but stored hashed".
///
/// So Unknown must pass, and OpenSSH stays the authority for first contact —
/// which it handles correctly, and can do against hashed entries.
#[test]
fn an_unknown_key_does_not_block_because_it_may_only_be_stored_hashed() {
    use openxterm::host_keys::{preconnect_decision, preconnect_report, HostKeyState};

    let scanned = "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpresented0000000000000000000000000000000
";

    // A genuinely unseen host.
    let first_contact = preconnect_report(scanned, "", "app.example.com", 22);
    assert!(matches!(
        first_contact.first(),
        Some(HostKeyState::Unknown { .. })
    ));
    assert!(
        preconnect_decision(&first_contact).allows_connection(),
        "first contact must not be refused by this gate"
    );

    // The same host, already trusted, but stored hashed. Indistinguishable
    // from the above on this side.
    let hashed = "|1|F1JlWl0nMzJXQm4vQ0RlUDhCQlk=|Q2hhbmdlZEhhc2hlZEVudHJ5PT0= ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpresented0000000000000000000000000000000
";
    let hashed_report = preconnect_report(scanned, hashed, "app.example.com", 22);
    assert!(
        matches!(hashed_report.first(), Some(HostKeyState::Unknown { .. })),
        "a hashed entry cannot be matched by name, so this reads as Unknown"
    );
    assert!(
        preconnect_decision(&hashed_report).allows_connection(),
        "refusing here would lock out every user with hashed known_hosts"
    );
}

/// One bad key among several still blocks: a host presenting a changed
/// ed25519 key alongside an untouched RSA key is still a host to refuse.
#[test]
fn one_changed_key_blocks_even_beside_a_matching_one() {
    use openxterm::host_keys::{preconnect_decision, preconnect_report};

    let stored = concat!(
        "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGtrusted00000000000000000000000000000000000\n",
        "app.example.com ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQCsteady00000000000000000000000000000000000\n",
    );
    let scanned = concat!(
        "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGdifferent00000000000000000000000000000000\n",
        "app.example.com ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQCsteady00000000000000000000000000000000000\n",
    );

    let report = preconnect_report(scanned, stored, "app.example.com", 22);
    assert_eq!(report.len(), 2, "both algorithms should be classified");
    assert!(
        !preconnect_decision(&report).allows_connection(),
        "a single changed key is enough to refuse"
    );
}

/// An empty report means the scan found nothing to judge. That is not evidence
/// of a bad key, and the scan path already reports its own error, so this must
/// not become a second refusal on top.
#[test]
fn an_empty_report_is_not_treated_as_a_bad_key() {
    use openxterm::host_keys::{blocking_warnings, preconnect_decision};

    assert!(preconnect_decision(&[]).allows_connection());
    assert!(blocking_warnings(&[]).is_empty());
}
