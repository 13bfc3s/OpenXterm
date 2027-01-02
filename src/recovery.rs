//! What a persistent shell can be recovered from, encrypted.
//!
//! The owner of a shell writes its recent output and its folder to a file, for
//! the case that it ends without the shell being closed: a reboot, a crash.
//! Both can hold secrets, so the file is encrypted with a key that only the
//! desktop's keyring has. Without a keyring nothing is written: a shell then
//! outlives the window, but not the computer.

use std::io::{self, Read};

use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use zeroize::Zeroizing;

use crate::credentials::{CredentialSecret, CredentialStore};
use crate::diagnostics::{AppError, ErrorKind};
use crate::sessions::CredentialRef;

/// Where the key is in the keyring.
pub const KEYRING_REFERENCE: &str = "keyring://openxterm/shell-recovery-key";

const KEY_LEN: usize = 32;

/// The start of every encrypted file, and its version. After it come the nonce
/// and the encrypted contents with their tag.
const MAGIC: &[u8] = b"OXR1";

fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| io::Error::other("no random numbers"))?;
    Ok(bytes)
}

/// The key of every recovery file of one user.
pub struct RecoveryKey(Zeroizing<[u8; KEY_LEN]>);

impl RecoveryKey {
    pub fn generate() -> io::Result<Self> {
        Ok(Self(Zeroizing::new(random()?)))
    }

    /// The key in `store`, where one is made if there is none yet.
    pub fn from_keyring(store: &mut impl CredentialStore) -> Result<Self, AppError> {
        let reference = CredentialRef::new(KEYRING_REFERENCE);
        let unusable = |reason: &str| {
            AppError::new(ErrorKind::Storage, "The key for saved shells is unusable")
                .with_diagnostic(reason.to_string())
        };
        if store.lookup(&reference)?.is_none() {
            let key = Self::generate().map_err(|error| unusable(&error.to_string()))?;
            store.store(&reference, key.to_secret())?;
        }
        // Read back even when it was made here: a key the keyring did not keep
        // would make files that nobody can open.
        let saved = store
            .lookup(&reference)?
            .ok_or_else(|| unusable("the keyring did not keep it"))?;
        Self::from_secret(&saved).ok_or_else(|| unusable("it is not a key"))
    }

    fn to_secret(&self) -> CredentialSecret {
        // Room for all of it, so that it is not moved while it grows.
        let mut text = String::with_capacity(KEY_LEN * 2);
        for byte in self.0.iter() {
            for digit in [byte >> 4, byte & 15] {
                text.push(char::from_digit(digit.into(), 16).expect("four bits"));
            }
        }
        CredentialSecret::new(text)
    }

    fn from_secret(secret: &CredentialSecret) -> Option<Self> {
        let digits = secret.expose().as_bytes();
        if digits.len() != KEY_LEN * 2 {
            return None;
        }
        let mut key = Zeroizing::new([0; KEY_LEN]);
        let digit = |letter: u8| char::from(letter).to_digit(16);
        for (byte, &[high, low]) in key.iter_mut().zip(digits.as_chunks::<2>().0) {
            *byte = (digit(high)? << 4 | digit(low)?) as u8;
        }
        Some(Self(key))
    }

    /// The key as its bytes, for the pipe to the owner of a shell.
    pub fn bytes(&self) -> &[u8] {
        &*self.0
    }

    /// The key from the other end of that pipe.
    pub fn read(pipe: &mut impl Read) -> io::Result<Self> {
        let mut key = Zeroizing::new([0; KEY_LEN]);
        pipe.read_exact(&mut *key)?;
        Ok(Self(key))
    }

    fn cipher(&self) -> LessSafeKey {
        LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &*self.0).expect("a key of its length"))
    }

    /// The file for shell `id` with `contents` in it.
    pub fn seal(&self, id: u64, contents: &[u8]) -> io::Result<Vec<u8>> {
        // Never the same twice: a file is written every few seconds at most,
        // and it takes billions before chance repeats one.
        let nonce: [u8; NONCE_LEN] = random()?;
        let mut sealed = contents.to_vec();
        self.cipher()
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(id.to_be_bytes()),
                &mut sealed,
            )
            .map_err(|_| io::Error::other("could not encrypt"))?;
        Ok([MAGIC, &nonce, &sealed].concat())
    }

    /// What is in the file of shell `id`. `None` when it was not written with
    /// this key for this shell, or was changed since.
    pub fn open(&self, id: u64, file: &[u8]) -> Option<Vec<u8>> {
        let (nonce, sealed) = file.strip_prefix(MAGIC)?.split_at_checked(NONCE_LEN)?;
        let mut contents = sealed.to_vec();
        let length = self
            .cipher()
            .open_in_place(
                Nonce::try_assume_unique_for_key(nonce).ok()?,
                Aad::from(id.to_be_bytes()),
                &mut contents,
            )
            .ok()?
            .len();
        contents.truncate(length);
        Some(contents)
    }
}

/// Whether `file` is one of [`RecoveryKey::seal`]'s.
pub fn is_sealed(file: &[u8]) -> bool {
    file.starts_with(MAGIC)
}
