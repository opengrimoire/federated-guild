//! The states of a member. Each step takes the state and gives the next one.
//!
//! The runtime stores the new state together with the message before it sends the message. It keeps stored states encrypted and never restores an old one.

use ed25519_dalek::SigningKey;
use rand_core::CryptoRng;
use zeroize::Zeroizing;

use crate::crypto::{
    Identity, Secret, Sign, apply_mask, commit_own_mask, open, own_mask_key, pair_mask_key,
    public_key, random_secret, seal, share_key, split,
};
use crate::messages::{
    Confirmation, Confirmations, Contribution, Delivery, Keys, Reader, Reveal, Shares, join,
};
use crate::opening::{Opening, OpeningCheck};
use crate::{Error, Members, Session};

/// Writes the parts of a state. The buffer has its final size from the start, so no copy stays behind.
fn write(parts: &[&[u8]]) -> Zeroizing<Vec<u8>> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(
        parts.iter().map(|part| part.len()).sum(),
    ));
    for part in parts {
        bytes.extend_from_slice(part);
    }
    bytes
}

/// Finds this member in the session, with the key that it signs with.
fn own_position(session: &Session, key: &SigningKey) -> Result<usize, Error> {
    session.position(&Identity::from(key)).ok_or(Error::Absent)
}

/// The two pieces of one owner that this member keeps.
#[derive(Clone)]
struct Pieces {
    seed: Secret,
    mask: Secret,
}

/// After exchange 1: the secrets of the two new keys.
pub struct Prepared {
    context: [u8; 32],
    share: Secret,
    mask: Secret,
}

impl Prepared {
    /// Makes new keys for one sum, and the message with their public parts.
    pub fn new(key: &SigningKey, context: [u8; 32], rng: &mut impl CryptoRng) -> (Self, Keys) {
        let share = random_secret(rng);
        let mask = random_secret(rng);
        let keys = Keys::signed(key, &context, public_key(&share), public_key(&mask));
        (
            Self {
                context,
                share,
                mask,
            },
            keys,
        )
    }

    /// Exchange 2: splits the secrets of this member and encrypts one part for each other member.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Session`] when the keys are for another sum, and [`Error::Absent`] when the group does not have this member with its own keys.
    pub fn share(
        self,
        key: &SigningKey,
        session: &Session,
        rng: &mut impl CryptoRng,
    ) -> Result<(Shared, Shares), Error> {
        if &self.context != session.context() {
            return Err(Error::Session);
        }
        let position = own_position(session, key)?;
        let own = session.member(position)?;
        if own.share != public_key(&self.share)
            || own.mask != public_key(&self.mask)
            || !session.eligible().contains(position)
        {
            return Err(Error::Absent);
        }
        let seed = random_secret(rng);
        let seeds = split(&seed, session.threshold(), session.size(), rng)?;
        let masks = split(&self.mask, session.threshold(), session.size(), rng)?;
        let mut sealed = Vec::with_capacity(session.size() - 1);
        for (receiver, to) in session.members().iter().enumerate() {
            if receiver == position {
                continue;
            }
            let secret = share_key(
                session.hash(),
                &self.share,
                &to.share,
                &own.identity,
                &to.identity,
            )?;
            sealed.push(seal(
                &secret,
                session.hash(),
                &own.identity,
                &to.identity,
                &join(&seeds[receiver], &masks[receiver]),
                rng,
            )?);
        }
        let state = Shared {
            session: *session.hash(),
            share: self.share,
            mask: self.mask,
            seed,
            own: Pieces {
                seed: seeds[position].clone(),
                mask: masks[position].clone(),
            },
        };
        Ok((state, Shares(sealed)))
    }

    /// Writes the state. The bytes contain secrets.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        write(&[&self.context, self.share.as_ref(), self.mask.as_ref()])
    }

    /// Reads a stored state.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let state = Self {
            context: reader.array()?,
            share: reader.secret()?,
            mask: reader.secret()?,
        };
        reader.end()?;
        Ok(state)
    }
}

/// After exchange 2: the secrets of the keys, the seed of the own mask, and the own pieces.
pub struct Shared {
    session: [u8; 32],
    share: Secret,
    mask: Secret,
    seed: Secret,
    own: Pieces,
}

impl Shared {
    /// Exchange 3: opens the pieces of the others, and masks the numbers of this member.
    ///
    /// # Errors
    ///
    /// Returns [`Error::OutOfBounds`] when a value is outside its declared bounds, and the reason when the pieces are not acceptable. No numbers leave the computer then.
    pub fn contribute(
        self,
        key: &SigningKey,
        session: &Session,
        delivery: &Delivery,
        values: &[i128],
    ) -> Result<(Contributed, Contribution), Error> {
        if &self.session != session.hash() {
            return Err(Error::Session);
        }
        let position = own_position(session, key)?;
        let own = session.member(position)?;
        let mut present = delivery.senders;
        if !present.insert(position) || !present.is_subset(session.eligible()) {
            return Err(Error::Group);
        }
        if present.len() < session.quorum() {
            return Err(Error::TooFew);
        }
        if delivery.senders.len() != delivery.pieces.len() {
            return Err(Error::Malformed);
        }
        let mut masked = encode(session, values)?;

        let mut received = delivery.pieces.iter();
        let mut pieces = Vec::with_capacity(present.len());
        for sender in present.iter() {
            if sender == position {
                pieces.push(self.own.clone());
                continue;
            }
            let from = session.member(sender)?;
            let secret = share_key(
                session.hash(),
                &self.share,
                &from.share,
                &from.identity,
                &own.identity,
            )?;
            let sealed = received.next().ok_or(Error::Malformed)?;
            let opened = open(
                &secret,
                session.hash(),
                &from.identity,
                &own.identity,
                sealed,
            )?;
            let mut reader = Reader(opened.as_ref());
            pieces.push(Pieces {
                seed: reader.secret()?,
                mask: reader.secret()?,
            });
        }

        apply_mask(
            &mut masked,
            &own_mask_key(session.hash(), &self.seed, &own.identity),
            Sign::Add,
        );
        for other in present.iter().filter(|other| *other != position) {
            let other = session.member(other)?;
            let mask = pair_mask_key(
                session.hash(),
                &self.mask,
                &other.mask,
                &own.identity,
                &other.identity,
            )?;
            apply_mask(
                &mut masked,
                &mask,
                pair_sign(&own.identity, &other.identity),
            );
        }
        let state = Contributed {
            session: self.session,
            present,
            pieces,
        };
        let commitment = commit_own_mask(session.hash(), &self.seed, &own.identity);
        Ok((
            state,
            Contribution::signed(key, session, commitment, &masked),
        ))
    }

    /// Writes the state. The bytes contain secrets.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        write(&[
            &self.session,
            self.share.as_ref(),
            self.mask.as_ref(),
            self.seed.as_ref(),
            self.own.seed.as_ref(),
            self.own.mask.as_ref(),
        ])
    }

    /// Reads a stored state.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let state = Self {
            session: reader.array()?,
            share: reader.secret()?,
            mask: reader.secret()?,
            seed: reader.secret()?,
            own: Pieces {
                seed: reader.secret()?,
                mask: reader.secret()?,
            },
        };
        reader.end()?;
        Ok(state)
    }
}

/// How the first member uses the mask that it has in common with the other one.
pub(crate) fn pair_sign(own: &Identity, other: &Identity) -> Sign {
    if own > other {
        Sign::Add
    } else {
        Sign::Subtract
    }
}

/// Checks the values against their bounds and writes them modulo 2^128.
fn encode(session: &Session, values: &[i128]) -> Result<Vec<u128>, Error> {
    if values.len() != session.length() {
        return Err(Error::Length);
    }
    values
        .iter()
        .zip(session.bounds())
        .enumerate()
        .map(|(index, (value, bounds))| {
            if bounds.contain(*value) {
                Ok(value.cast_unsigned())
            } else {
                Err(Error::OutOfBounds { index })
            }
        })
        .collect()
}

fn pieces_to_bytes(session: &[u8; 32], sets: &[Members], pieces: &[Pieces]) -> Zeroizing<Vec<u8>> {
    let sets: Vec<_> = sets.iter().map(|set| set.to_bytes()).collect();
    let mut parts: Vec<&[u8]> = vec![session];
    parts.extend(sets.iter().map(|set| set.as_slice()));
    for piece in pieces {
        parts.push(piece.seed.as_ref());
        parts.push(piece.mask.as_ref());
    }
    write(&parts)
}

fn read_pieces(reader: &mut Reader<'_>, count: usize) -> Result<Vec<Pieces>, Error> {
    (0..count)
        .map(|_| {
            Ok(Pieces {
                seed: reader.secret()?,
                mask: reader.secret()?,
            })
        })
        .collect()
}

/// After exchange 3: only the pieces that can open the masks of the group.
pub struct Contributed {
    session: [u8; 32],
    present: Members,
    pieces: Vec<Pieces>,
}

impl Contributed {
    /// Exchange 4: signs the members that sent pieces and the list of contributors.
    ///
    /// The caller applies the disclosure rules to the list and writes the list into its history before this step. A member signs one list for each session.
    ///
    /// # Errors
    ///
    /// Returns the reason when the list is too small, does not have this member, or has somebody who sent no pieces.
    pub fn confirm(
        self,
        key: &SigningKey,
        session: &Session,
        contributors: Members,
    ) -> Result<(Confirmed, Confirmation), Error> {
        if &self.session != session.hash() {
            return Err(Error::Session);
        }
        if !contributors.contains(own_position(session, key)?) {
            return Err(Error::Absent);
        }
        session.check_contributors(contributors, self.present)?;
        let state = Confirmed {
            session: self.session,
            present: self.present,
            contributors,
            pieces: self.pieces,
        };
        let confirmation = Confirmation::signed(key, session, self.present, contributors);
        Ok((state, confirmation))
    }

    /// Writes the state. The bytes contain secrets.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        pieces_to_bytes(&self.session, &[self.present], &self.pieces)
    }

    /// Reads a stored state.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let hash = reader.array()?;
        let present = reader.members(session.size())?;
        let pieces = read_pieces(&mut reader, present.len())?;
        reader.end()?;
        Ok(Self {
            session: hash,
            present,
            pieces,
        })
    }
}

/// After exchange 4: the pieces, and the only list that this member signs.
pub struct Confirmed {
    session: [u8; 32],
    present: Members,
    contributors: Members,
    pieces: Vec<Pieces>,
}

impl Confirmed {
    /// Exchange 5: gives one piece for each member that sent pieces. For a contributor it opens the own mask, and for a member that left it opens the mask key, never both.
    ///
    /// # Errors
    ///
    /// Returns the reason when too few contributors signed the same list.
    pub fn reveal(
        self,
        session: &Session,
        confirmations: &Confirmations,
    ) -> Result<(Waiting, Reveal), Error> {
        if &self.session != session.hash() {
            return Err(Error::Session);
        }
        confirmations.verify(session, self.present, self.contributors)?;
        let pieces = self
            .present
            .iter()
            .zip(&self.pieces)
            .map(|(owner, pieces)| {
                if self.contributors.contains(owner) {
                    pieces.seed.clone()
                } else {
                    pieces.mask.clone()
                }
            })
            .collect();
        let state = Waiting {
            session: self.session,
            signed: Some(self.contributors),
        };
        let reveal = Reveal {
            present: self.present,
            pieces,
        };
        Ok((state, reveal))
    }

    /// The state of a member that stops after its signature. It gives no pieces, but it can still check the total.
    pub fn leave(self) -> Waiting {
        Waiting {
            session: self.session,
            signed: Some(self.contributors),
        }
    }

    /// Writes the state. The bytes contain secrets.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        pieces_to_bytes(
            &self.session,
            &[self.present, self.contributors],
            &self.pieces,
        )
    }

    /// Reads a stored state.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let hash = reader.array()?;
        let present = reader.members(session.size())?;
        let contributors = reader.members(session.size())?;
        let pieces = read_pieces(&mut reader, present.len())?;
        reader.end()?;
        Ok(Self {
            session: hash,
            present,
            contributors,
            pieces,
        })
    }
}

/// After exchange 5, or for somebody who was absent: no secrets, only what is necessary to check the total.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    session: [u8; 32],
    signed: Option<Members>,
}

impl Waiting {
    /// The state of the server, or of a member that signed no list in this session.
    pub fn without_signature(session: &Session) -> Self {
        Self {
            session: *session.hash(),
            signed: None,
        }
    }

    /// Starts the check of the total.
    ///
    /// # Errors
    ///
    /// Returns the reason when the opening is not for this session or not for the list that this member signed.
    pub fn check<'a>(
        &self,
        session: &'a Session,
        opening: &'a Opening,
    ) -> Result<OpeningCheck<'a>, Error> {
        if &self.session != session.hash() {
            return Err(Error::Session);
        }
        if self
            .signed
            .is_some_and(|signed| signed != opening.contributors)
        {
            return Err(Error::Contributors);
        }
        OpeningCheck::new(session, opening)
    }

    /// Writes the state.
    pub fn to_bytes(&self) -> Vec<u8> {
        let signed = self.signed.unwrap_or_default();
        [self.session.as_slice(), &signed.to_bytes()].concat()
    }

    /// Reads a stored state.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let hash = reader.array()?;
        let signed = reader.members(session.size())?;
        reader.end()?;
        Ok(Self {
            session: hash,
            signed: (!signed.is_empty()).then_some(signed),
        })
    }
}

#[cfg(test)]
impl Contributed {
    /// The pieces of each owner, first of the seed and then of the mask secret.
    pub(crate) fn pieces_for_test(&self) -> Vec<(Secret, Secret)> {
        self.pieces
            .iter()
            .map(|pieces| (pieces.seed.clone(), pieces.mask.clone()))
            .collect()
    }
}
