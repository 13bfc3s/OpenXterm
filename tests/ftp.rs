//! FTP/FTPS decisions that need no server: certificate trust, how a refusal
//! is described, which listing names are safe, and listing parsing. The
//! network side is in `tests/live_ftp.rs`.

use openxterm::controllers::remote_transfer::{
    certificate_decision, certificate_message, grouped_fingerprint, listing_name_is_safe,
    CertificateDecision, CertificateFault, MAX_LISTING_ENTRIES,
};
use openxterm::ftp::{
    certificate_fault, certificate_fingerprint, entries_from_listing, partial_path, FtpPlan,
};
use openxterm::sessions::{SessionProfile, TransferProtocol};
use openxterm::sftp::{RemoteEntryKind, RemotePath};
use rustls::CertificateError;

#[test]
fn only_the_pinned_certificate_is_accepted_after_a_failed_verification() {
    let fingerprint = "ab".repeat(32);
    assert_eq!(
        certificate_decision(Some(&fingerprint), &fingerprint),
        CertificateDecision::AcceptPinned
    );
    assert_eq!(
        certificate_decision(Some(&fingerprint.to_uppercase()), &fingerprint),
        CertificateDecision::AcceptPinned
    );
    assert_eq!(
        certificate_decision(Some(&"cd".repeat(32)), &fingerprint),
        CertificateDecision::Refuse
    );
    assert_eq!(
        certificate_decision(None, &fingerprint),
        CertificateDecision::Refuse
    );
    // A truncated or empty pin never matches anything.
    assert_eq!(
        certificate_decision(Some(""), ""),
        CertificateDecision::Refuse
    );
    assert_eq!(
        certificate_decision(Some("ab"), "ab"),
        CertificateDecision::Refuse
    );
}

#[test]
fn certificate_faults_are_named_for_what_the_user_can_do() {
    let invalid = |error| rustls::Error::InvalidCertificate(error);
    assert_eq!(
        certificate_fault(&invalid(CertificateError::UnknownIssuer)),
        CertificateFault::UnknownIssuer
    );
    assert_eq!(
        certificate_fault(&invalid(CertificateError::NotValidForName)),
        CertificateFault::WrongName
    );
    assert_eq!(
        certificate_fault(&invalid(CertificateError::Expired)),
        CertificateFault::Expired
    );
    assert_eq!(
        certificate_fault(&invalid(CertificateError::Revoked)),
        CertificateFault::Revoked
    );
    assert!(!CertificateFault::Revoked.can_be_trusted());
    assert!(CertificateFault::UnknownIssuer.can_be_trusted());
    let message = certificate_message(
        "files.example.com",
        CertificateFault::WrongName,
        &"0a".repeat(32),
    );
    assert!(message.contains("files.example.com"));
    assert!(message.contains("different server name"));
    assert!(message.contains("0A:0A:0A"));
    assert_eq!(grouped_fingerprint("ab12cd"), "AB:12:CD");
    assert_eq!(certificate_fingerprint(b"").len(), 64);
}

#[test]
fn hostile_listing_names_are_dropped() {
    for name in ["notes.txt", "a b", ".hidden", "..dots"] {
        assert!(listing_name_is_safe(name), "{name}");
    }
    for name in [
        "",
        ".",
        "..",
        "../../.bashrc",
        "a/b",
        "a\nb",
        "a\rb",
        "a\0b",
    ] {
        assert!(!listing_name_is_safe(name), "{name:?}");
    }
}

#[test]
fn mlsd_and_unix_listings_become_entries_under_the_directory() {
    let dir = RemotePath::new("/home/tester").unwrap();
    let mlsd = vec![
        "type=cdir;modify=20261029120000; .".to_string(),
        "type=pdir;modify=20261029120000; ..".to_string(),
        "type=dir;modify=20261029120000;UNIX.mode=0755; projects".to_string(),
        "type=file;size=42;modify=20261029120000;UNIX.mode=0644; notes.txt".to_string(),
    ];
    let entries = entries_from_listing(&dir, &mlsd, true);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(entries[0].path.as_str(), "/home/tester/projects");
    assert_eq!(entries[0].kind, RemoteEntryKind::Directory);
    assert_eq!(entries[1].path.as_str(), "/home/tester/notes.txt");
    assert_eq!(entries[1].size(), 42);

    let unix = vec![
        "drwxr-xr-x    2 1000     1000         4096 Oct 29 12:00 projects".to_string(),
        "-rw-r--r--    1 1000     1000           42 Oct 29 12:00 notes.txt".to_string(),
        "lrwxrwxrwx    1 1000     1000            9 Oct 29 12:00 link -> notes.txt".to_string(),
        "garbage line".to_string(),
    ];
    let entries = entries_from_listing(&RemotePath::new("/").unwrap(), &unix, false);
    let kinds: Vec<(&str, RemoteEntryKind)> = entries
        .iter()
        .map(|entry| (entry.path.as_str(), entry.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("/projects", RemoteEntryKind::Directory),
            ("/notes.txt", RemoteEntryKind::File),
            ("/link", RemoteEntryKind::Symlink)
        ]
    );
}

#[test]
fn a_huge_listing_is_cut_off() {
    let dir = RemotePath::new("/big").unwrap();
    let lines: Vec<String> = (0..MAX_LISTING_ENTRIES + 10)
        .map(|i| format!("type=file;size=1; f{i}"))
        .collect();
    assert_eq!(
        entries_from_listing(&dir, &lines, true).len(),
        MAX_LISTING_ENTRIES
    );
}

#[test]
fn a_download_is_written_beside_its_destination_until_complete() {
    assert_eq!(
        partial_path(std::path::Path::new("/tmp/x/notes.txt")),
        std::path::Path::new("/tmp/x/.notes.txt.openxterm-part")
    );
}

#[test]
fn only_sessions_set_to_ftp_get_an_ftp_plan() {
    let mut profile = SessionProfile::ssh("box", "box.example.com", "alice");
    assert_eq!(FtpPlan::for_profile(&profile), None);
    profile.file_transfer.protocol = TransferProtocol::Ftps;
    profile.file_transfer.trusted_certificate = Some("ab".repeat(32));
    let plan = FtpPlan::for_profile(&profile).unwrap();
    assert_eq!(plan.endpoint.port, 21);
    assert_eq!(plan.trusted_certificate, Some("ab".repeat(32)));
}
