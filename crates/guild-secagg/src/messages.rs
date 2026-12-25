//! The messages of the five exchanges. Each one has exactly one way to be written, and its length is known before it is read.

use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

use crate::crypto::{
    Identity, PIECES, Purpose, SEALED, SECRET, SIGNATURE, Secret, VALUE, commit_own_mask, is_weak,
    sign, verify,
};
use crate::{Error, Members, Session};
use zeroize::Zeroizing;

/// Reads parts with a fixed length from the front of a message.
pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (part, rest) = self.0.split_first_chunk::<N>().ok_or(Error::Malformed)?;
        self.0 = rest;
        Ok(*part)
    }

    pub(crate) fn secret(&mut self) -> Result<Secret, Error> {
        self.array().map(Zeroizing::new)
    }

    pub(crate) fn members(&mut self, size: usize) -> Result<Members, Error> {
        Members::from_bytes(&self.array::<{ Members::BYTES }>()?, size)
    }

    /// Reads `count` parts of the same length. The message must have all of them, so a wrong count reserves no memory.
    pub(crate) fn arrays<const N: usize>(&mut self, count: usize) -> Result<Vec<[u8; N]>, Error> {
        (0..count).map(|_| self.array()).collect()
    }

    pub(crate) fn secrets(&mut self, count: usize) -> Result<Vec<Secret>, Error> {
        (0..count).map(|_| self.secret()).collect()
    }

    pub(crate) fn rest(self) -> &'a [u8] {
        self.0
    }

    pub(crate) fn end(self) -> Result<(), Error> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Error::Malformed)
        }
    }
}

/// Exchange 1: the public keys of one member for one sum, signed with its identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    pub(crate) identity: Identity,
    pub(crate) share: [u8; 32],
    pub(crate) mask: [u8; 32],
    pub(crate) signature: [u8; SIGNATURE],
}

impl Keys {
    pub(crate) fn signed(
        key: &SigningKey,
        context: &[u8; 32],
        share: [u8; 32],
        mask: [u8; 32],
    ) -> Self {
        Self {
            identity: Identity::from(key),
            share,
            mask,
            signature: sign(key, Purpose::KeysSignature, &[context, &share, &mask]),
        }
    }

    /// The organization that sent the keys.
    pub fn identity(&self) -> Identity {
        self.identity
    }

    /// Checks the signature for a sum, and that the keys are not weak.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Signature`] or [`Error::PublicKey`].
    pub fn verify(&self, context: &[u8; 32]) -> Result<(), Error> {
        if is_weak(&self.share) || is_weak(&self.mask) {
            return Err(Error::PublicKey);
        }
        verify(
            &self.identity,
            Purpose::KeysSignature,
            &[context, &self.share, &self.mask],
            &self.signature,
        )
    }

    /// Writes the message.
    pub fn to_bytes(&self) -> Vec<u8> {
        [
            self.identity.0.as_slice(),
            &self.share,
            &self.mask,
            &self.signature,
        ]
        .concat()
    }

    /// Reads the message. It does not check the signature.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let keys = Self {
            identity: Identity(reader.array()?),
            share: reader.array()?,
            mask: reader.array()?,
            signature: reader.array()?,
        };
        reader.end()?;
        Ok(keys)
    }
}

/// Exchange 2: the encrypted pieces of one member for each other member, in the order of the group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shares(pub(crate) Vec<[u8; SEALED]>);

impl Shares {
    /// Writes the message.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.0.concat()
    }

    /// Reads the message.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let shares = Self(reader.arrays(session.size() - 1)?);
        reader.end()?;
        Ok(shares)
    }

    /// The pieces from the member at `sender` for the member at `receiver`.
    pub(crate) fn piece(&self, sender: usize, receiver: usize) -> Option<&[u8; SEALED]> {
        match receiver.cmp(&sender) {
            std::cmp::Ordering::Less => self.0.get(receiver),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => self.0.get(receiver - 1),
        }
    }
}

/// Answer to exchange 2: the pieces that the other members addressed to one member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub(crate) senders: Members,
    pub(crate) pieces: Vec<[u8; SEALED]>,
}

impl Delivery {
    /// Writes the message.
    pub fn to_bytes(&self) -> Vec<u8> {
        [self.senders.to_bytes().as_slice(), &self.pieces.concat()].concat()
    }

    /// Reads the message.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong or a sender is outside the group.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let senders = reader.members(session.size())?;
        let pieces = reader.arrays(senders.len())?;
        reader.end()?;
        Ok(Self { senders, pieces })
    }
}

/// Exchange 3: the masked numbers of one member and its commitment to the seed of its own mask, signed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contribution {
    signature: [u8; SIGNATURE],
    commitment: [u8; 32],
    masked: Vec<u8>,
}

impl Contribution {
    pub(crate) fn signed(
        key: &SigningKey,
        session: &Session,
        commitment: [u8; 32],
        masked: &[u128],
    ) -> Self {
        let masked: Vec<u8> = masked
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let signature = sign(
            key,
            Purpose::ContributionSignature,
            &[session.hash(), &commitment, &Sha256::digest(&masked)],
        );
        Self {
            signature,
            commitment,
            masked,
        }
    }

    /// Checks the signature of the member at a position.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Signature`], or [`Error::Group`] when nobody has this position.
    pub fn verify(&self, session: &Session, sender: usize) -> Result<(), Error> {
        verify(
            &session.member(sender)?.identity,
            Purpose::ContributionSignature,
            &[
                session.hash(),
                &self.commitment,
                &Sha256::digest(&self.masked),
            ],
            &self.signature,
        )
    }

    /// Whether a seed is the one that the member at a position used for its own mask.
    pub(crate) fn has_seed(
        &self,
        session: &Session,
        sender: usize,
        seed: &Secret,
    ) -> Result<bool, Error> {
        let member = session.member(sender)?;
        Ok(commit_own_mask(session.hash(), seed, &member.identity) == self.commitment)
    }

    /// Adds the masked numbers to a total, modulo 2^128.
    pub(crate) fn add_to(&self, total: &mut [u128]) {
        for (sum, bytes) in total.iter_mut().zip(self.masked.as_chunks::<VALUE>().0) {
            *sum = sum.wrapping_add(u128::from_le_bytes(*bytes));
        }
    }

    /// Writes the message.
    pub fn to_bytes(&self) -> Vec<u8> {
        [self.signature.as_slice(), &self.commitment, &self.masked].concat()
    }

    /// Reads the message. It does not check the signature.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let signature = reader.array()?;
        let commitment = reader.array()?;
        let masked = reader.rest();
        if masked.len() != session.length() * VALUE {
            return Err(Error::Malformed);
        }
        Ok(Self {
            signature,
            commitment,
            masked: masked.to_vec(),
        })
    }
}

/// Exchange 4: the signature of one member under the members that sent pieces and the list of contributors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Confirmation(pub(crate) [u8; SIGNATURE]);

impl Confirmation {
    pub(crate) fn signed(
        key: &SigningKey,
        session: &Session,
        present: Members,
        contributors: Members,
    ) -> Self {
        Self(sign(
            key,
            Purpose::ContributorsSignature,
            &[
                session.hash(),
                &present.to_bytes(),
                &contributors.to_bytes(),
            ],
        ))
    }

    /// Checks the signature of the member at a position under both sets.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Signature`], or [`Error::Group`] when nobody has this position.
    pub fn verify(
        &self,
        session: &Session,
        sender: usize,
        present: Members,
        contributors: Members,
    ) -> Result<(), Error> {
        verify(
            &session.member(sender)?.identity,
            Purpose::ContributorsSignature,
            &[
                session.hash(),
                &present.to_bytes(),
                &contributors.to_bytes(),
            ],
            &self.0,
        )
    }

    /// Writes the message.
    pub fn to_bytes(&self) -> [u8; 64] {
        self.0
    }

    /// Reads the message. It does not check the signature.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        bytes.try_into().map(Self).map_err(|_| Error::Malformed)
    }
}

/// Answer to exchange 4: the signatures of the members that confirmed the same sets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Confirmations {
    pub(crate) signers: Members,
    pub(crate) signatures: Vec<Confirmation>,
}

impl Confirmations {
    /// Collects signatures. The iterator gives them in the order of the positions.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when a position is repeated or out of order.
    pub fn new(signatures: impl IntoIterator<Item = (usize, Confirmation)>) -> Result<Self, Error> {
        let mut all = Self::default();
        let mut last = None;
        for (position, signature) in signatures {
            if last.is_some_and(|last| position <= last) || !all.signers.insert(position) {
                return Err(Error::Malformed);
            }
            last = Some(position);
            all.signatures.push(signature);
        }
        Ok(all)
    }

    /// Checks that enough different contributors signed both sets.
    pub(crate) fn verify(
        &self,
        session: &Session,
        present: Members,
        contributors: Members,
    ) -> Result<(), Error> {
        if !self.signers.is_subset(contributors) {
            return Err(Error::Contributors);
        }
        if self.signers.len() < session.threshold() || self.signers.len() != self.signatures.len() {
            return Err(Error::TooFew);
        }
        self.signers
            .iter()
            .zip(&self.signatures)
            .try_for_each(|(position, signature)| {
                signature.verify(session, position, present, contributors)
            })
    }

    /// Writes the message.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = self.signers.to_bytes().to_vec();
        for signature in &self.signatures {
            bytes.extend_from_slice(&signature.0);
        }
        bytes
    }

    pub(crate) fn read(reader: &mut Reader<'_>, size: usize) -> Result<Self, Error> {
        let signers = reader.members(size)?;
        let signatures = reader.arrays(signers.len())?;
        Ok(Self {
            signers,
            signatures: signatures.into_iter().map(Confirmation).collect(),
        })
    }

    /// Reads the message. It does not check the signatures.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong or somebody is outside the group.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let confirmations = Self::read(&mut reader, session.size())?;
        reader.end()?;
        Ok(confirmations)
    }
}

/// Exchange 5: one piece for each member that sent pieces. It opens the own mask of a contributor, or the mask key of a member that left.
#[derive(Clone, PartialEq, Eq)]
pub struct Reveal {
    pub(crate) present: Members,
    pub(crate) pieces: Vec<Secret>,
}

impl std::fmt::Debug for Reveal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Reveal")
            .field("present", &self.present)
            .finish_non_exhaustive()
    }
}

impl Reveal {
    /// Writes the message.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(Vec::with_capacity(
            Members::BYTES + self.pieces.len() * SECRET,
        ));
        bytes.extend_from_slice(&self.present.to_bytes());
        for piece in &self.pieces {
            bytes.extend_from_slice(piece.as_ref());
        }
        bytes
    }

    /// Reads the message.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong or somebody is outside the group.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let present = reader.members(session.size())?;
        let pieces = reader.secrets(present.len())?;
        reader.end()?;
        Ok(Self { present, pieces })
    }
}

/// The two pieces of one owner, as they travel.
pub(crate) fn join(seed: &Secret, mask: &Secret) -> Zeroizing<[u8; PIECES]> {
    let mut pieces = Zeroizing::new([0; PIECES]);
    pieces[..SECRET].copy_from_slice(seed.as_ref());
    pieces[SECRET..].copy_from_slice(mask.as_ref());
    pieces
}
