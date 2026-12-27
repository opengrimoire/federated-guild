use chacha20::ChaCha20;
use chacha20::cipher::{KeyIvInit, StreamCipher};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hkdf::Hkdf;
use rand_core::{CryptoRng, UnwrapErr};
use sha2::{Digest, Sha256};
use vsss_rs::Gf256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use crate::Error;

pub(crate) const SECRET: usize = 32;
pub(crate) const SIGNATURE: usize = 64;
pub(crate) const VALUE: usize = 16;
const NONCE: usize = 12;
const TAG: usize = 16;
/// The two pieces for one receiver.
pub(crate) const PIECES: usize = 2 * SECRET;
/// The two pieces, encrypted, with the nonce in front.
pub(crate) const SEALED: usize = NONCE + PIECES + TAG;
/// Bytes of a mask that are in memory at one time.
const MASK_BUFFER: usize = 256 * VALUE;

pub(crate) type Secret = Zeroizing<[u8; SECRET]>;

/// The public key that identifies an organization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Identity(pub [u8; 32]);

impl From<&SigningKey> for Identity {
    fn from(key: &SigningKey) -> Self {
        Self(key.verifying_key().to_bytes())
    }
}

/// Random numbers of the operating system.
///
/// It panics when the operating system cannot give random numbers, because no secret would be safe then.
pub fn system_random() -> impl CryptoRng {
    UnwrapErr(getrandom::SysRng)
}

/// What a hash, a key or a signature is for. Each use has its own text, so no value fits in two places.
#[derive(Clone, Copy)]
pub(crate) enum Purpose {
    Session,
    Group,
    Basis,
    KeysSignature,
    ContributionSignature,
    ContributorsSignature,
    Share,
    PairMask,
    OwnMaskCommitment,
    OwnMask,
}

impl Purpose {
    fn label(self) -> &'static [u8] {
        match self {
            Self::Session => b"federated-guild secure-sum 1 session",
            Self::Group => b"federated-guild secure-sum 1 group",
            Self::Basis => b"federated-guild secure-sum 1 basis",
            Self::KeysSignature => b"federated-guild secure-sum 1 keys",
            Self::ContributionSignature => b"federated-guild secure-sum 1 contribution",
            Self::ContributorsSignature => b"federated-guild secure-sum 1 contributors",
            Self::Share => b"federated-guild secure-sum 1 share",
            Self::PairMask => b"federated-guild secure-sum 1 pair mask",
            Self::OwnMask => b"federated-guild secure-sum 1 own mask",
            Self::OwnMaskCommitment => b"federated-guild secure-sum 1 own mask commitment",
        }
    }

    /// The label with its length in front, and then the parts. Each part has a fixed length or comes after its count.
    fn message(self, parts: &[&[u8]]) -> Vec<u8> {
        let label = self.label();
        let mut message =
            Vec::with_capacity(1 + label.len() + parts.iter().map(|p| p.len()).sum::<usize>());
        message.push(label.len() as u8);
        message.extend_from_slice(label);
        for part in parts {
            message.extend_from_slice(part);
        }
        message
    }

    /// A hash that gets its parts one after the other.
    pub(crate) fn hasher(self) -> Sha256 {
        Sha256::new_with_prefix(self.message(&[]))
    }
}

pub(crate) fn sign(key: &SigningKey, purpose: Purpose, parts: &[&[u8]]) -> [u8; SIGNATURE] {
    key.sign(&purpose.message(parts)).to_bytes()
}

pub(crate) fn verify(
    identity: &Identity,
    purpose: Purpose,
    parts: &[&[u8]],
    signature: &[u8; SIGNATURE],
) -> Result<(), Error> {
    VerifyingKey::from_bytes(&identity.0)
        .and_then(|key| {
            key.verify_strict(&purpose.message(parts), &Signature::from_bytes(signature))
        })
        .map_err(|_| Error::Signature)
}

pub(crate) fn random_secret(rng: &mut impl CryptoRng) -> Secret {
    let mut secret = Zeroizing::new([0; SECRET]);
    rng.fill_bytes(secret.as_mut());
    secret
}

pub(crate) fn public_key(secret: &Secret) -> [u8; 32] {
    PublicKey::from(&StaticSecret::from(**secret)).to_bytes()
}

/// Whether a public key is unsafe. A key is safe when it has the only accepted form of its point, and when its agreement depends on the secret. All secrets are multiples of the cofactor, so one secret is enough to know.
pub(crate) fn is_weak(public: &[u8; 32]) -> bool {
    !is_canonical(public)
        || !StaticSecret::from([1; SECRET])
            .diffie_hellman(&PublicKey::from(*public))
            .was_contributory()
}

/// Whether a public key is under `2^255 - 19`. X25519 accepts larger numbers as other names of the same points.
fn is_canonical(public: &[u8; 32]) -> bool {
    let [first, middle @ .., last] = public;
    *last < 0x7f || (*last == 0x7f && (*first < 0xed || middle.iter().any(|byte| *byte != 0xff)))
}

/// The commitment of a member to the seed of its own mask. The seed has 256 random bits, so nobody can guess it from the commitment.
pub(crate) fn commit_own_mask(session: &[u8; 32], seed: &Secret, member: &Identity) -> [u8; 32] {
    let mut hasher = Purpose::OwnMaskCommitment.hasher();
    hasher.update(session);
    hasher.update(member.0);
    hasher.update(seed.as_ref());
    hasher.finalize().into()
}

/// Derives the key of one purpose between two members.
fn derive(
    session: &[u8; 32],
    secret: &[u8],
    purpose: Purpose,
    from: &Identity,
    to: &Identity,
) -> Secret {
    let mut key = Zeroizing::new([0; SECRET]);
    Hkdf::<Sha256>::new(Some(session), secret)
        .expand(&purpose.message(&[&from.0, &to.0]), key.as_mut())
        .expect("32 bytes are a valid length for HKDF with SHA-256");
    key
}

fn agree(secret: &Secret, public: &[u8; 32]) -> Result<x25519_dalek::SharedSecret, Error> {
    let shared = StaticSecret::from(**secret).diffie_hellman(&PublicKey::from(*public));
    if shared.was_contributory() {
        Ok(shared)
    } else {
        Err(Error::PublicKey)
    }
}

/// The key of the pieces that one member sends to another one.
pub(crate) fn share_key(
    session: &[u8; 32],
    secret: &Secret,
    public: &[u8; 32],
    from: &Identity,
    to: &Identity,
) -> Result<Secret, Error> {
    let shared = agree(secret, public)?;
    Ok(derive(session, shared.as_bytes(), Purpose::Share, from, to))
}

/// The key of the mask that two members have in common.
pub(crate) fn pair_mask_key(
    session: &[u8; 32],
    secret: &Secret,
    public: &[u8; 32],
    one: &Identity,
    other: &Identity,
) -> Result<Secret, Error> {
    let shared = agree(secret, public)?;
    Ok(derive(
        session,
        shared.as_bytes(),
        Purpose::PairMask,
        one.min(other),
        one.max(other),
    ))
}

/// The key of the mask that only one member has.
pub(crate) fn own_mask_key(session: &[u8; 32], seed: &Secret, member: &Identity) -> Secret {
    derive(session, seed.as_ref(), Purpose::OwnMask, member, member)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sign {
    Add,
    Subtract,
}

/// Adds the numbers of a mask to a vector, or subtracts them, modulo 2^128.
pub(crate) fn apply_mask(vector: &mut [u128], key: &Secret, sign: Sign) {
    let mut cipher = ChaCha20::new(&(**key).into(), &[0; NONCE].into());
    let mut buffer = Zeroizing::new([0; MASK_BUFFER]);
    for values in vector.chunks_mut(MASK_BUFFER / VALUE) {
        buffer.fill(0);
        cipher.apply_keystream(buffer.as_mut());
        for (value, bytes) in values.iter_mut().zip(buffer.as_chunks::<VALUE>().0) {
            let mask = u128::from_le_bytes(*bytes);
            *value = match sign {
                Sign::Add => value.wrapping_add(mask),
                Sign::Subtract => value.wrapping_sub(mask),
            };
        }
    }
}

fn associated_data(session: &[u8; 32], from: &Identity, to: &Identity) -> Vec<u8> {
    [session.as_slice(), &from.0, &to.0].concat()
}

/// Encrypts the two pieces for one receiver.
pub(crate) fn seal(
    key: &Secret,
    session: &[u8; 32],
    from: &Identity,
    to: &Identity,
    pieces: &[u8; PIECES],
    rng: &mut impl CryptoRng,
) -> Result<[u8; SEALED], Error> {
    let mut nonce = [0; NONCE];
    rng.fill_bytes(&mut nonce);
    let payload = Payload {
        msg: pieces,
        aad: &associated_data(session, from, to),
    };
    let encrypted = ChaCha20Poly1305::new(&(**key).into())
        .encrypt(&Nonce::from(nonce), payload)
        .map_err(|_| Error::Internal)?;
    let mut sealed = [0; SEALED];
    sealed[..NONCE].copy_from_slice(&nonce);
    sealed[NONCE..].copy_from_slice(&encrypted);
    Ok(sealed)
}

/// Opens the two pieces from one sender.
pub(crate) fn open(
    key: &Secret,
    session: &[u8; 32],
    from: &Identity,
    to: &Identity,
    sealed: &[u8; SEALED],
) -> Result<Zeroizing<[u8; PIECES]>, Error> {
    let (nonce, encrypted) = sealed
        .split_first_chunk::<NONCE>()
        .ok_or(Error::Malformed)?;
    let payload = Payload {
        msg: encrypted,
        aad: &associated_data(session, from, to),
    };
    let opened = Zeroizing::new(
        ChaCha20Poly1305::new(&(**key).into())
            .decrypt(&Nonce::from(*nonce), payload)
            .map_err(|_| Error::Piece)?,
    );
    let mut pieces = Zeroizing::new([0; PIECES]);
    pieces.copy_from_slice(&opened);
    Ok(pieces)
}

/// Splits a secret in pieces, one for each position of the group.
pub(crate) fn split(
    secret: &Secret,
    threshold: usize,
    size: usize,
    rng: &mut impl CryptoRng,
) -> Result<Vec<Secret>, Error> {
    let shares = Zeroizing::new(
        Gf256::split_bytes(threshold, size, secret.as_ref(), rng).map_err(|_| Error::Internal)?,
    );
    if shares.len() != size {
        return Err(Error::Internal);
    }
    shares
        .iter()
        .enumerate()
        .map(|(position, share)| {
            let (first, piece) = share.split_first().ok_or(Error::Internal)?;
            if usize::from(*first) != position + 1 {
                return Err(Error::Internal);
            }
            Ok(Zeroizing::new(
                piece.try_into().map_err(|_| Error::Internal)?,
            ))
        })
        .collect()
}

/// Recovers a secret from exactly as many pieces as the threshold. Each piece comes with the position of its owner.
pub(crate) fn combine(pieces: &[(usize, Secret)], threshold: usize) -> Result<Secret, Error> {
    if pieces.len() != threshold {
        return Err(Error::TooFew);
    }
    let mut shares = Zeroizing::new(Vec::with_capacity(threshold));
    for (position, piece) in pieces {
        let coordinate = u8::try_from(position + 1).map_err(|_| Error::Internal)?;
        let mut share = Vec::with_capacity(1 + SECRET);
        share.push(coordinate);
        share.extend_from_slice(piece.as_ref());
        shares.push(share);
    }
    let secret = Zeroizing::new(Gf256::combine_bytes(&*shares).map_err(|_| Error::Internal)?);
    Ok(Zeroizing::new(
        secret.as_slice().try_into().map_err(|_| Error::Internal)?,
    ))
}
