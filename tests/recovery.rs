//! What persistent shells are saved as, and the key for it.
use openxterm::credentials::{CredentialSecret, CredentialStore, InMemoryCredentialStore};
use openxterm::recovery::{is_sealed, RecoveryKey, KEYRING_REFERENCE};
use openxterm::sessions::CredentialRef;

const SAVED: &[u8] = b"{\"text\":\"the output of a shell\"}";

#[test]
fn what_is_sealed_opens_with_the_same_key_for_the_same_shell() {
    let key = RecoveryKey::generate().unwrap();
    let file = key.seal(7, SAVED).unwrap();
    assert!(is_sealed(&file));
    assert!(!is_sealed(SAVED));
    assert!(!file
        .windows(6)
        .any(|part| SAVED.windows(6).any(|plain| plain == part)));
    assert_eq!(key.open(7, &file).as_deref(), Some(SAVED));

    assert_eq!(key.open(8, &file), None, "another shell's file");
    let other = RecoveryKey::generate().unwrap();
    assert_eq!(other.open(7, &file), None, "another key");
}

#[test]
fn the_same_output_never_looks_the_same_twice() {
    let key = RecoveryKey::generate().unwrap();
    assert_ne!(key.seal(7, SAVED).unwrap(), key.seal(7, SAVED).unwrap());
}

#[test]
fn a_file_that_was_changed_or_cut_does_not_open() {
    let key = RecoveryKey::generate().unwrap();
    let file = key.seal(7, SAVED).unwrap();
    for at in 0..file.len() {
        let mut changed = file.clone();
        changed[at] ^= 1;
        assert_eq!(key.open(7, &changed), None, "byte {at}");
        assert_eq!(key.open(7, &file[..at]), None, "cut at {at}");
    }
}

#[test]
fn the_keyring_gets_one_key_and_keeps_it() {
    let mut keyring = InMemoryCredentialStore::available();
    let made = RecoveryKey::from_keyring(&mut keyring).unwrap();
    let found = RecoveryKey::from_keyring(&mut keyring).unwrap();
    assert_eq!(made.bytes(), found.bytes());
    assert_ne!(made.bytes(), [0; 32]);
    assert_ne!(made.bytes(), RecoveryKey::generate().unwrap().bytes());

    let mut pipe = made.bytes();
    assert_eq!(RecoveryKey::read(&mut pipe).unwrap().bytes(), made.bytes());
    assert!(RecoveryKey::read(&mut &made.bytes()[..31]).is_err());
}

#[test]
fn without_a_keyring_there_is_no_key() {
    let mut keyring = InMemoryCredentialStore::unavailable("no keyring here");
    assert!(RecoveryKey::from_keyring(&mut keyring).is_err());
}

/// Replacing it would make every saved shell unreadable for good.
#[test]
fn an_entry_that_is_not_a_key_is_reported_and_kept() {
    let reference = CredentialRef::new(KEYRING_REFERENCE);
    for wrong in ["", "too short", &"g".repeat(64), &"é".repeat(32)] {
        let mut keyring = InMemoryCredentialStore::available();
        keyring
            .store(&reference, CredentialSecret::new(wrong))
            .unwrap();
        assert!(RecoveryKey::from_keyring(&mut keyring).is_err());
        let kept = keyring.lookup(&reference).unwrap().unwrap();
        assert_eq!(kept.expose(), wrong);
    }
}
