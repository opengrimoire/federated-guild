//! Encryption of what the local database must not show.
//!
//! The database has the key of the organization, the states of running sums and the prepared rows. They are encrypted under a key that is somewhere else: in the keyring of the system, or in a file for the program without a screen.

use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use guild_protocol::hex;
use rand_core::CryptoRng;
use zeroize::Zeroizing;

use crate::{Error, Result};

const KEY: usize = 32;
const NONCE: usize = 24;

/// The key of the local database.
#[derive(Clone)]
pub struct VaultKey(Zeroizing<[u8; KEY]>);

impl VaultKey {
    /// Makes a new key.
    pub fn random(rng: &mut impl CryptoRng) -> Self {
        let mut key = Zeroizing::new([0; KEY]);
        rng.fill_bytes(key.as_mut());
        Self(key)
    }

    /// The text to store in a keyring or a file.
    pub fn to_text(&self) -> Zeroizing<String> {
        Zeroizing::new(hex::encode(self.0.as_ref()))
    }

    /// Reads the text of a key. A person can write it in groups, with spaces or hyphens between them.
    pub fn from_text(text: &str) -> Option<Self> {
        let text: Zeroizing<String> = Zeroizing::new(
            text.chars()
                .filter(|sign| !sign.is_whitespace() && *sign != '-')
                .map(|sign| sign.to_ascii_lowercase())
                .collect(),
        );
        hex::decode_array(&text).map(|key| Self(Zeroizing::new(key)))
    }

    /// Reads the key from a file, or makes the file when it does not exist. Only the user can read the new file.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be used or does not contain a key.
    pub fn from_file(path: &Path, rng: &mut impl CryptoRng) -> std::io::Result<Self> {
        if !path.try_exists()? {
            Self::create_file(path, rng)?;
        }
        let mut text = Zeroizing::new(String::with_capacity(4 * KEY));
        std::fs::File::open(path)?
            .take(4 * KEY as u64)
            .read_to_string(&mut text)?;
        Self::from_text(&text)
            .ok_or_else(|| std::io::Error::new(ErrorKind::InvalidData, "it is not a key"))
    }

    /// Writes a complete file under another name first, so a crash never leaves a part of a key at `path`.
    fn create_file(path: &Path, rng: &mut impl CryptoRng) -> std::io::Result<()> {
        let mut number = [0; 8];
        rng.fill_bytes(&mut number);
        let draft = path.with_extension(format!("{:016x}", u64::from_le_bytes(number)));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&draft)?;
        file.write_all(Self::random(rng).to_text().as_bytes())?;
        file.sync_all()?;
        drop(file);
        // A link never replaces the key that another process wrote at the same time.
        let linked = match std::fs::hard_link(&draft, path) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
            other => other,
        };
        std::fs::remove_file(&draft)?;
        linked?;
        #[cfg(unix)]
        if let Some(folder) = path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
        {
            std::fs::File::open(folder)?.sync_all()?;
        }
        Ok(())
    }
}

/// Encrypts and opens parts of the database.
pub(crate) struct Vault(XChaCha20Poly1305);

/// What an encrypted part is, and which row it belongs to. A part does not open in another place.
#[derive(Clone, Copy)]
pub(crate) struct Place<'a>(pub &'static str, pub &'a [&'a [u8]]);

impl Place<'_> {
    fn bytes(self) -> Vec<u8> {
        let mut bytes = self.0.as_bytes().to_vec();
        for part in self.1 {
            bytes.push(0);
            bytes.extend_from_slice(part);
        }
        bytes
    }
}

impl Vault {
    pub fn new(key: &VaultKey) -> Self {
        Self(XChaCha20Poly1305::new((&*key.0).into()))
    }

    pub fn seal(&self, place: Place<'_>, content: &[u8], rng: &mut impl CryptoRng) -> Vec<u8> {
        let mut nonce = [0; NONCE];
        rng.fill_bytes(&mut nonce);
        let payload = Payload {
            msg: content,
            aad: &place.bytes(),
        };
        let mut sealed = nonce.to_vec();
        sealed.extend(
            self.0
                .encrypt(&XNonce::from(nonce), payload)
                .expect("the content is far smaller than the limit of the cipher"),
        );
        sealed
    }

    pub fn open(&self, place: Place<'_>, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let (nonce, content) = sealed
            .split_first_chunk::<NONCE>()
            .ok_or(Error::Broken("an encrypted part is too short"))?;
        let payload = Payload {
            msg: content,
            aad: &place.bytes(),
        };
        self.0
            .decrypt(&XNonce::from(*nonce), payload)
            .map(Zeroizing::new)
            .map_err(|_| Error::WrongKey)
    }
}

#[cfg(test)]
mod tests {
    use guild_secagg::system_random;

    use super::*;

    #[test]
    fn opens_a_part_only_in_its_place_and_with_its_key() {
        let rng = &mut system_random();
        let vault = Vault::new(&VaultKey::random(rng));
        let sealed = vault.seal(Place("state", &[b"study", b"1"]), b"secret", rng);
        let open =
            |vault: &Vault, place| vault.open(place, &sealed).map(|content| content.to_vec());
        assert_eq!(
            open(&vault, Place("state", &[b"study", b"1"])).unwrap(),
            b"secret"
        );
        assert!(open(&vault, Place("state", &[b"study", b"2"])).is_err());
        assert!(open(&vault, Place("key", &[b"study", b"1"])).is_err());
        let other = Vault::new(&VaultKey::random(rng));
        assert!(open(&other, Place("state", &[b"study", b"1"])).is_err());
    }

    #[test]
    fn a_person_can_write_a_key_in_groups() {
        let key = VaultKey::random(&mut system_random());
        let text = key.to_text().to_uppercase();
        let (first, last) = text.split_at(30);
        let written = format!(" {first} - {last}\n");
        assert_eq!(
            VaultKey::from_text(&written).unwrap().to_text(),
            key.to_text()
        );
        assert!(VaultKey::from_text(first).is_none());
    }

    #[test]
    fn a_key_file_gives_the_same_key_again() {
        let rng = &mut system_random();
        let folder = crate::tests::Folder::new();
        let path = folder.0.join("key");
        let first = VaultKey::from_file(&path, rng).unwrap();
        let second = VaultKey::from_file(&path, rng).unwrap();
        assert_eq!(first.to_text(), second.to_text());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::write(&path, "not a key").unwrap();
        assert!(VaultKey::from_file(&path, rng).is_err());
    }
}
